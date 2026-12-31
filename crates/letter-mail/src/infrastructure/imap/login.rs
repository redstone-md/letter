use async_imap::{Authenticator, Client, Session, error::Error};
use letter_accounts::{Credential, Endpoint};
use secrecy::{ExposeSecret, SecretString};

use super::{super::discretion::without_secret, transport::BoxedStream, wire::Refusal};
use crate::domain::error::MailError;

/// Logs in with a password, or with a token through XOAUTH2.
pub(super) async fn login(
    client: Client<BoxedStream>,
    endpoint: &Endpoint,
    credential: &Credential,
) -> Result<Session<BoxedStream>, MailError> {
    let session = match credential {
        Credential::Password(password) => {
            client
                .login(&endpoint.username, password.expose_secret())
                .await
        }
        Credential::AccessToken(token) => {
            let answers = TokenLogin::new(&endpoint.username, token);
            client.authenticate("XOAUTH2", answers).await
        }
    };
    session.map_err(|(error, _)| match error {
        Error::No(reason) | Error::Bad(reason) => {
            Refusal::from_library(&without_secret(&reason, credential)).of_login()
        }
        other => MailError::Imap(other),
    })
}

/// Sends the token once. A server that refuses it asks again with the reason
/// and ends the login only after an empty answer.
struct TokenLogin(Option<String>);

impl TokenLogin {
    fn new(username: &str, token: &SecretString) -> Self {
        let token = token.expose_secret();
        Self(Some(format!(
            "user={username}\x01auth=Bearer {token}\x01\x01"
        )))
    }
}

impl Authenticator for TokenLogin {
    type Response = String;

    fn process(&mut self, _challenge: &[u8]) -> String {
        self.0.take().unwrap_or_default()
    }
}
