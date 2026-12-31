//! The whole sign-in, with a small stand-in for the provider's servers.

use std::{collections::HashMap, sync::Arc};

use letter_accounts::{
    Account, BrowserPages, BrowserSignIn, Credential, CredentialError, Credentials,
    MemorySecretStore, OAuthProvider, PendingSignIn, Registration, Registrations, SecretKey,
    SecretStore, SignIn,
};
use oauth2::{PkceCodeChallenge, PkceCodeVerifier};
use reqwest::StatusCode;
use secrecy::ExposeSecret;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use url::Url;

type Fields = HashMap<String, String>;

/// `{"preferred_username":"ann@contoso.example","name":"Ann"}`
const IDENTITY: &str =
    "eyJwcmVmZXJyZWRfdXNlcm5hbWUiOiJhbm5AY29udG9zby5leGFtcGxlIiwibmFtZSI6IkFubiJ9";

fn tokens(access: &str, refresh: &str, seconds: u32) -> (u16, String) {
    let body = format!(
        r#"{{"token_type":"Bearer","expires_in":{seconds},"access_token":"{access}",
            "refresh_token":"{refresh}","id_token":"x.{IDENTITY}.x"}}"#
    );
    (200, body)
}

/// Gives the prepared answers in order and returns what it was sent.
async fn token_server(
    mut provider: OAuthProvider,
    answers: Vec<(u16, String)>,
) -> (BrowserSignIn, tokio::task::JoinHandle<Vec<Fields>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let requests = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().await.expect("a request");
            let mut text = String::new();
            let fields = loop {
                let mut chunk = [0; 4096];
                let read = stream.read(&mut chunk).await.expect("a request");
                text.push_str(&String::from_utf8_lossy(&chunk[..read]));
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = head
                    .to_lowercase()
                    .split_once("content-length: ")
                    .and_then(|(_, rest)| rest.lines().next()?.parse::<usize>().ok());
                if length == Some(body.len()) {
                    break url::form_urlencoded::parse(body.as_bytes())
                        .into_owned()
                        .collect();
                }
            };
            requests.push(fields);
            let answer = format!(
                "HTTP/1.1 {status} x\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(answer.as_bytes())
                .await
                .expect("an answer");
        }
        requests
    });
    provider.token = format!("http://127.0.0.1:{port}/token");
    let registration = Registration {
        client_id: "letter-id".into(),
        client_secret: "letter-secret".into(),
    };
    let sign_in = BrowserSignIn::new(provider, registration).expect("a client");
    (sign_in, requests)
}

fn query(pending: &PendingSignIn) -> Fields {
    let url = Url::parse(pending.url()).expect("an address");
    url.query_pairs().into_owned().collect()
}

fn pages() -> BrowserPages {
    BrowserPages {
        accepted: "Welcome".into(),
        refused: "Refused".into(),
    }
}

async fn visit(redirect: &str, query: &str) -> (StatusCode, String) {
    let page = reqwest::get(format!("{redirect}/?{query}"))
        .await
        .expect("a page");
    (page.status(), page.text().await.expect("its text"))
}

#[tokio::test]
async fn a_sign_in_yields_an_account_that_renews_its_own_access() {
    let (sign_in, requests) = token_server(
        OAuthProvider::microsoft(),
        vec![
            tokens("first", "refresh-1", 0),
            tokens("second", "refresh-2", 3600),
            (400, r#"{"error":"invalid_grant"}"#.into()),
        ],
    )
    .await;
    let pending = sign_in.begin("").expect("a sign-in");
    let asked = query(&pending);
    let redirect = asked["redirect_uri"].clone();
    let state = asked["state"].clone();
    let browser = tokio::spawn(async move {
        let forged = visit(&redirect, "code=stolen&state=guess").await;
        let real = visit(&redirect, &format!("code=real&state={state}")).await;
        (forged, real)
    });

    let signed = pending.finish(pages()).await.expect("a signed-in user");

    let (forged, real) = browser.await.expect("a browser");
    assert_eq!(forged.0, StatusCode::NOT_FOUND);
    assert!(real.1.contains("Welcome"));
    let account = signed.account("", "").expect("an account");
    assert_eq!(account.address, "ann@contoso.example");
    assert_eq!(account.name, "Ann");
    assert_eq!(account.sign_in, SignIn::Microsoft);
    assert_eq!(account.smtp.host, "smtp.office365.com");

    let secrets = Arc::new(MemorySecretStore::default());
    let credentials = Credentials::new(secrets.clone(), vec![sign_in]);
    credentials
        .accept(&account.id, signed)
        .await
        .expect("saved tokens");
    // The first token is already too old, the second is used twice.
    for _ in 0..2 {
        let credential = credentials.of(&account).await.expect("access");
        let Credential::AccessToken(token) = credential else {
            panic!("a password was offered");
        };
        assert_eq!(token.expose_secret(), "second");
    }
    let kept = secrets
        .get(&SecretKey::account(&account.id))
        .expect("a secret");
    assert_eq!(kept.expose_secret(), "refresh-2");

    credentials.forget_token(&account.id);
    let ended = credentials.of(&account).await;
    assert!(matches!(ended, Err(CredentialError::SignInAgain)));

    let sent = requests.await.expect("the requests");
    assert_eq!(sent[0]["code"], "real");
    assert_eq!(sent[0]["client_id"], "letter-id");
    let verifier = PkceCodeVerifier::new(sent[0]["code_verifier"].clone());
    let challenge = PkceCodeChallenge::from_code_verifier_sha256(&verifier);
    assert_eq!(asked["code_challenge"], challenge.as_str());
    assert_eq!(sent[1]["refresh_token"], "refresh-1");
}

#[tokio::test]
async fn a_refusal_in_the_browser_is_reported() {
    let (sign_in, _) = token_server(OAuthProvider::microsoft(), Vec::new()).await;
    let pending = sign_in.begin("ann@outlook.com").expect("a sign-in");
    let asked = query(&pending);
    assert_eq!(asked["login_hint"], "ann@outlook.com");
    let answer = format!(
        "error=access_denied&error_description=No+thanks&state={}",
        asked["state"]
    );
    let redirect = asked["redirect_uri"].clone();
    let browser = tokio::spawn(async move { visit(&redirect, &answer).await });

    let refused = pending.finish(pages()).await;

    assert!(matches!(refused, Err(CredentialError::Refused(reason)) if reason == "No thanks"));
    assert!(browser.await.expect("a browser").1.contains("Refused"));
}

#[tokio::test]
async fn the_usual_errors_of_google_are_told_apart() {
    let (sign_in, _) = token_server(OAuthProvider::google(), Vec::new()).await;
    for (code, is_expected) in [
        (
            "access_denied",
            (|it| matches!(it, CredentialError::Declined)) as fn(&CredentialError) -> bool,
        ),
        ("admin_policy_enforced", |it| {
            matches!(it, CredentialError::BlockedByAdministrator)
        }),
    ] {
        let pending = sign_in.begin("").expect("a sign-in");
        let asked = query(&pending);
        let answer = format!("error={code}&state={}", asked["state"]);
        let redirect = asked["redirect_uri"].clone();
        tokio::spawn(async move { visit(&redirect, &answer).await });
        let refused = pending.finish(pages()).await.expect_err("a refusal");
        assert!(is_expected(&refused), "{code}: {refused}");
    }

    let answer = (401, r#"{"error":"invalid_client"}"#.to_owned());
    let (sign_in, _requests) = token_server(OAuthProvider::google(), vec![answer]).await;
    let pending = sign_in.begin("").expect("a sign-in");
    let asked = query(&pending);
    let (redirect, state) = (asked["redirect_uri"].clone(), asked["state"].clone());
    tokio::spawn(async move { visit(&redirect, &format!("code=real&state={state}")).await });
    let refused = pending.finish(pages()).await;
    assert!(matches!(refused, Err(CredentialError::UnknownProgram)));
}

#[tokio::test]
async fn google_must_grant_access_to_mail() {
    for (scope, is_granted) in [("openid https://mail.google.com/", true), ("openid", false)] {
        // `{"email":"ann@gmail.com","name":"Ann"}`
        let body = format!(
            r#"{{"token_type":"Bearer","access_token":"a","refresh_token":"r","scope":"{scope}",
                "id_token":"x.eyJlbWFpbCI6ImFubkBnbWFpbC5jb20iLCJuYW1lIjoiQW5uIn0.x"}}"#
        );
        let (sign_in, requests) = token_server(OAuthProvider::google(), vec![(200, body)]).await;
        let pending = sign_in.begin("").expect("a sign-in");
        let asked = query(&pending);
        let (redirect, state) = (asked["redirect_uri"].clone(), asked["state"].clone());
        tokio::spawn(async move { visit(&redirect, &format!("code=real&state={state}")).await });

        let signed = pending.finish(pages()).await;

        let sent = requests.await.expect("the requests");
        assert_eq!(sent[0]["client_secret"], "letter-secret");
        if is_granted {
            let account = signed.expect("a user").account("", "").expect("an account");
            assert_eq!(account.address, "ann@gmail.com");
            assert_eq!(account.sign_in, SignIn::Google);
            assert_eq!(account.imap.host, "imap.gmail.com");
        } else {
            assert!(matches!(signed, Err(CredentialError::NoMailAccess)));
        }
    }
}

#[tokio::test]
async fn access_from_an_earlier_registration_is_renewed_with_it() {
    let refused = |error: &str| (401, format!(r#"{{"error":"{error}"}}"#));
    let answers = vec![
        refused("unauthorized_client"),
        tokens("third", "refresh-3", 3600),
        refused("invalid_grant"),
        refused("invalid_client"),
    ];
    let (sign_in, requests) = token_server(OAuthProvider::google(), answers).await;
    let named = |id: &str| Registration {
        client_id: id.into(),
        client_secret: "secret".into(),
    };
    sign_in.register(Registrations {
        current: named("built-in"),
        earlier: Some(named("own")),
    });
    let mut ann = Account::from_address("Ann", "ann@gmail.com").expect("an account");
    ann.sign_in = SignIn::Google;
    let secrets = Arc::new(MemorySecretStore::default());
    let key = SecretKey::account(&ann.id);
    secrets.set(&key, "refresh-2".into()).expect("saved");
    let credentials = Credentials::new(secrets, vec![sign_in]);

    let access = credentials.of(&ann).await;
    assert!(
        matches!(access, Ok(Credential::AccessToken(token)) if token.expose_secret() == "third")
    );
    // Neither knows it any more, and signing in anew helps.
    credentials.forget_token(&ann.id);
    let ended = credentials.of(&ann).await;
    assert!(matches!(ended, Err(CredentialError::SignInAgain)));

    let sent = requests.await.expect("the requests");
    let ids: Vec<_> = sent.iter().map(|it| it["client_id"].as_str()).collect();
    assert_eq!(ids, ["built-in", "own", "built-in", "own"]);
}
