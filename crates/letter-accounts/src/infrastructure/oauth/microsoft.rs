use std::{sync::RwLock, time::Duration};

use oauth2::{
    AuthUrl, AuthorizationCode, Client, ClientId, CsrfToken, EndpointNotSet, EndpointSet,
    HttpRequest, HttpResponse, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, RefreshToken,
    RequestTokenError, Scope, StandardRevocableToken, TokenUrl,
    basic::{
        BasicErrorResponse, BasicErrorResponseType, BasicRevocationErrorResponse,
        BasicTokenIntrospectionResponse,
    },
    url::ParseError,
};
use reqwest::redirect::Policy;
use secrecy::{ExposeSecret, SecretString};

use super::{
    callback::{BrowserPages, CallbackListener},
    tokens::{Renewed, SignedIn, Tokens, access_token, refresh_token},
};
use crate::domain::credential::CredentialError;

const SCOPES: &[&str] = &[
    "https://outlook.office.com/IMAP.AccessAsUser.All",
    "https://outlook.office.com/SMTP.Send",
    "offline_access",
    "openid",
    "profile",
];
const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);
const REQUEST_LIMIT: Duration = Duration::from_secs(30);
type OAuthClient = Client<
    BasicErrorResponse,
    Tokens,
    BasicTokenIntrospectionResponse,
    StandardRevocableToken,
    BasicRevocationErrorResponse,
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointSet,
>;

/// Where users sign in.
#[derive(Debug, Clone)]
pub struct Provider {
    pub authorize: String,
    pub token: String,
}

impl Default for Provider {
    fn default() -> Self {
        // `common` accepts personal, work and school accounts.
        let page = |name| format!("https://login.microsoftonline.com/common/oauth2/v2.0/{name}");
        Self {
            authorize: page("authorize"),
            token: page("token"),
        }
    }
}

/// Signs users in with Microsoft. Letter never sees their password.
pub struct MicrosoftSignIn {
    provider: Provider,
    client_id: RwLock<String>,
    http: reqwest::Client,
}

impl MicrosoftSignIn {
    pub fn new(provider: Provider, client_id: &str) -> Result<Self, CredentialError> {
        let http = reqwest::Client::builder()
            // Following redirects would send the code wherever they point.
            .redirect(Policy::none())
            .timeout(REQUEST_LIMIT)
            .build()
            .map_err(|error| CredentialError::Unreachable(error.to_string()))?;
        Ok(Self {
            provider,
            client_id: RwLock::new(client_id.trim().to_owned()),
            http,
        })
    }

    /// The id Letter has at Microsoft. It is public and identifies the program,
    /// not the user.
    pub fn set_client_id(&self, id: &str) {
        if let Ok(mut current) = self.client_id.write() {
            id.trim().clone_into(&mut current);
        }
    }

    /// Prepares a sign-in. The caller opens its address in the browser.
    pub fn begin(&self, address: &str) -> Result<PendingSignIn, CredentialError> {
        let listener = CallbackListener::bind()?;
        let redirect = RedirectUrl::new(listener.redirect_uri()).map_err(misconfigured)?;
        let client = self.client()?.set_redirect_uri(redirect);
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let mut request = client
            .authorize_url(CsrfToken::new_random)
            .add_scopes(scopes())
            .set_pkce_challenge(challenge);
        let address = address.trim();
        request = if address.is_empty() {
            // Without this a browser with one signed-in user skips the choice.
            request.add_extra_param("prompt", "select_account")
        } else {
            request.add_extra_param("login_hint", address)
        };
        let (url, state) = request.url();
        Ok(PendingSignIn {
            url: url.into(),
            state,
            verifier,
            listener,
            client,
            http: self.http.clone(),
        })
    }

    pub(crate) async fn renew(&self, refresh: &SecretString) -> Result<Renewed, CredentialError> {
        let http = self.http.clone();
        let tokens = self
            .client()?
            .exchange_refresh_token(&RefreshToken::new(refresh.expose_secret().to_owned()))
            .add_scopes(scopes())
            .request_async(&|request| send(http.clone(), request))
            .await
            .map_err(renewal_error)?;
        Ok(Renewed {
            access: access_token(&tokens),
            refresh: refresh_token(&tokens),
        })
    }

    fn client(&self) -> Result<OAuthClient, CredentialError> {
        let id = self
            .client_id
            .read()
            .map(|id| id.clone())
            .unwrap_or_default();
        if id.is_empty() {
            return Err(CredentialError::NotRegistered);
        }
        let authorize = AuthUrl::new(self.provider.authorize.clone()).map_err(misconfigured)?;
        let token = TokenUrl::new(self.provider.token.clone()).map_err(misconfigured)?;
        Ok(Client::new(ClientId::new(id))
            .set_auth_uri(authorize)
            .set_token_uri(token))
    }
}

/// A sign-in that waits for the user. Dropping it closes its port.
pub struct PendingSignIn {
    url: String,
    state: CsrfToken,
    verifier: PkceCodeVerifier,
    listener: CallbackListener,
    client: OAuthClient,
    http: reqwest::Client,
}

impl PendingSignIn {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub async fn finish(self, pages: BrowserPages) -> Result<SignedIn, CredentialError> {
        let waiting = self.listener.answer(self.state.secret(), pages);
        let answer = tokio::time::timeout(SIGN_IN_LIMIT, waiting)
            .await
            .map_err(|_| CredentialError::SignInTimeout)??;
        let code = answer
            .code
            .ok_or(CredentialError::Refused(readable(&answer.error)))?;
        let http = self.http;
        let tokens = self
            .client
            .exchange_code(AuthorizationCode::new(code))
            .set_pkce_verifier(self.verifier)
            .request_async(&|request| send(http.clone(), request))
            .await
            .map_err(token_error)?;
        let refresh = refresh_token(&tokens)
            .ok_or_else(|| CredentialError::Refused("no lasting access was granted".into()))?;
        let claims = tokens.extra_fields().claims().unwrap_or_default();
        Ok(SignedIn {
            access: access_token(&tokens),
            refresh,
            is_personal: claims.is_personal(),
            name: claims.name,
            username: claims.preferred_username,
        })
    }
}

fn scopes() -> impl Iterator<Item = Scope> {
    SCOPES.iter().map(|scope| Scope::new((*scope).to_owned()))
}

async fn send(http: reqwest::Client, request: HttpRequest) -> reqwest::Result<HttpResponse> {
    let response = http.execute(request.try_into()?).await?;
    let mut answer = HttpResponse::default();
    *answer.status_mut() = response.status();
    *answer.headers_mut() = response.headers().clone();
    *answer.body_mut() = response.bytes().await?.to_vec();
    Ok(answer)
}

type TokenError = RequestTokenError<reqwest::Error, BasicErrorResponse>;

/// Access ends when the user changes the password or withdraws the consent.
fn renewal_error(error: TokenError) -> CredentialError {
    if let RequestTokenError::ServerResponse(answer) = &error {
        let ended = match answer.error() {
            BasicErrorResponseType::InvalidGrant => true,
            BasicErrorResponseType::Extension(kind) => kind == "interaction_required",
            _ => false,
        };
        if ended {
            return CredentialError::SignInAgain;
        }
    }
    token_error(error)
}

fn token_error(error: TokenError) -> CredentialError {
    match error {
        RequestTokenError::ServerResponse(answer) => {
            let reason = answer.error_description().cloned();
            CredentialError::Refused(readable(&reason.unwrap_or_else(|| answer.to_string())))
        }
        RequestTokenError::Request(error) => {
            CredentialError::Unreachable(error.without_url().to_string())
        }
        // The answer itself may hold a token and must not be shown.
        RequestTokenError::Parse(error, _) => CredentialError::Unreachable(error.to_string()),
        RequestTokenError::Other(reason) => CredentialError::Unreachable(reason),
    }
}

/// Microsoft ends its reasons with numbers for its own support.
fn readable(reason: &str) -> String {
    let end = reason.find(" Trace ID:").unwrap_or(reason.len());
    reason[..end].trim().to_owned()
}

fn misconfigured(error: ParseError) -> CredentialError {
    CredentialError::Unreachable(error.to_string())
}
