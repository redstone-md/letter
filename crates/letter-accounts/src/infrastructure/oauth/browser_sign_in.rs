use std::{sync::RwLock, time::Duration};

use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, Client, ClientId, ClientSecret, CsrfToken,
    EndpointNotSet, EndpointSet, HttpRequest, HttpResponse, PkceCodeChallenge, PkceCodeVerifier,
    RedirectUrl, RefreshToken, RequestTokenError, Scope, StandardRevocableToken, TokenUrl,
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
    provider::{OAuthProvider, Registration},
    tokens::{Renewed, SignedIn, Tokens, access_token, lacks_scope, refresh_token},
};
use crate::domain::credential::{CredentialError, SignIn};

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

/// Signs users in on the page of their provider. Letter never sees their password.
pub struct BrowserSignIn {
    provider: OAuthProvider,
    registration: RwLock<Registration>,
    http: reqwest::Client,
}

impl BrowserSignIn {
    pub fn new(
        provider: OAuthProvider,
        registration: Registration,
    ) -> Result<Self, CredentialError> {
        let http = reqwest::Client::builder()
            // Following redirects would send the code wherever they point.
            .redirect(Policy::none())
            .timeout(REQUEST_LIMIT)
            .build()
            .map_err(|error| CredentialError::Unreachable(error.to_string()))?;
        Ok(Self {
            provider,
            registration: RwLock::new(registration),
            http,
        })
    }

    pub fn service(&self) -> SignIn {
        self.provider.service
    }

    pub fn register(&self, registration: Registration) {
        if let Ok(mut current) = self.registration.write() {
            *current = registration;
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
            .add_scopes(self.scopes())
            .set_pkce_challenge(challenge);
        for (name, value) in self.provider.parameters {
            request = request.add_extra_param(*name, *value);
        }
        let address = address.trim();
        if !address.is_empty() {
            request = request.add_extra_param("login_hint", address);
        } else if self.provider.parameters.is_empty() {
            // Without this a browser with one signed-in user skips the choice.
            request = request.add_extra_param("prompt", "select_account");
        }
        let (url, state) = request.url();
        Ok(PendingSignIn {
            url: url.into(),
            state,
            verifier,
            listener,
            client,
            http: self.http.clone(),
            service: self.provider.service,
            mail_scope: self.provider.scopes[0],
        })
    }

    pub(crate) async fn renew(&self, refresh: &SecretString) -> Result<Renewed, CredentialError> {
        let http = self.http.clone();
        let tokens = self
            .client()?
            .exchange_refresh_token(&RefreshToken::new(refresh.expose_secret().to_owned()))
            .add_scopes(self.scopes())
            .request_async(&|request| send(http.clone(), request))
            .await
            .map_err(renewal_error)?;
        Ok(Renewed {
            access: access_token(&tokens),
            refresh: refresh_token(&tokens),
        })
    }

    fn client(&self) -> Result<OAuthClient, CredentialError> {
        let Registration {
            client_id,
            client_secret,
        } = self
            .registration
            .read()
            .map(|registration| registration.clone())
            .unwrap_or_default();
        if client_id.is_empty() {
            return Err(CredentialError::NotRegistered);
        }
        let authorize = AuthUrl::new(self.provider.authorize.clone()).map_err(misconfigured)?;
        let token = TokenUrl::new(self.provider.token.clone()).map_err(misconfigured)?;
        let client = Client::new(ClientId::new(client_id))
            .set_auth_type(AuthType::RequestBody)
            .set_auth_uri(authorize)
            .set_token_uri(token);
        Ok(if client_secret.is_empty() {
            client
        } else {
            client.set_client_secret(ClientSecret::new(client_secret))
        })
    }

    fn scopes(&self) -> impl Iterator<Item = Scope> {
        let scopes = self.provider.scopes.iter();
        scopes.map(|scope| Scope::new((*scope).to_owned()))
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
    service: SignIn,
    mail_scope: &'static str,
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
        // On Google's page the user can untick the access to mail.
        if self.service == SignIn::Google && lacks_scope(&tokens, self.mail_scope) {
            return Err(CredentialError::NoMailAccess);
        }
        let refresh = refresh_token(&tokens)
            .ok_or_else(|| CredentialError::Refused("no lasting access was granted".into()))?;
        let claims = tokens.extra_fields().claims().unwrap_or_default();
        Ok(SignedIn {
            access: access_token(&tokens),
            refresh,
            service: self.service,
            provider: claims.mail_provider(self.service),
            username: claims.username(),
            name: claims.name,
        })
    }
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
