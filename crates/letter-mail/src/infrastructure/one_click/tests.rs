//! The request against an HTTPS server on this computer.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use rcgen::{CertifiedKey, generate_simple_self_signed};
use reqwest::Certificate;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{ServerConfig, crypto::aws_lc_rs::default_provider, pki_types::PrivateKeyDer},
};

use super::*;

const HOST: &str = "news.example";

/// Answers each path with a status and headers of its choice.
struct Server {
    address: SocketAddr,
    certificate: Vec<u8>,
    /// Whole requests, in small letters.
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    async fn start() -> Self {
        let CertifiedKey { cert, signing_key } =
            generate_simple_self_signed([HOST.to_owned()]).expect("a certificate");
        let key = PrivateKeyDer::Pkcs8(signing_key.serialize_der().into());
        let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .expect("the versions of TLS")
            .with_no_client_auth()
            .with_single_cert(vec![cert.der().clone()], key)
            .expect("a configuration");
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
        let address = listener.local_addr().expect("an address");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let Ok(mut stream) = acceptor.accept(stream).await else {
                    continue;
                };
                let request = read(&mut stream).await;
                let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                seen.lock().expect("the requests").push(request);
                if let Some(answer) = answer(&path) {
                    let answer = format!(
                        "HTTP/1.1 {answer}\r\nset-cookie: a=1\r\nconnection: close\r\n\
                         content-length: 0\r\n\r\n"
                    );
                    stream.write_all(answer.as_bytes()).await.ok();
                }
                stream.shutdown().await.ok();
            }
        });
        Self {
            address,
            certificate: cert.der().to_vec(),
            requests,
        }
    }

    /// Finds the names of the tests here, as the DNS would.
    fn client(&self) -> HttpsOneClick {
        let certificate = Certificate::from_der(&self.certificate).expect("a certificate");
        let client = Client::builder()
            .tls_certs_only([certificate])
            .resolve(HOST, self.address)
            .resolve("other.example", self.address);
        HttpsOneClick::build(client).expect("a client")
    }

    async fn asked(&self, path: &str) -> (UnsubscribeResult, Vec<String>) {
        let url = Url::parse(&format!("https://{HOST}{path}")).expect("an address");
        let result = self.client().request(url).await;
        let mut requests = self.requests.lock().expect("the requests");
        (result, std::mem::take(&mut *requests))
    }
}

async fn read(stream: &mut (impl tokio::io::AsyncRead + Unpin)) -> String {
    let mut stream = BufReader::new(stream);
    let mut request = String::new();
    while !request.ends_with("\r\n\r\n") {
        if stream.read_line(&mut request).await.unwrap_or_default() == 0 {
            return request;
        }
    }
    let mut body = vec![0; BODY.len()];
    stream.read_exact(&mut body).await.ok();
    request.to_lowercase() + &String::from_utf8_lossy(&body)
}

fn answer(path: &str) -> Option<&'static str> {
    Some(match path {
        "/ok" => "202 Accepted",
        "/moved" => "308 Permanent Redirect\r\nlocation: /ok",
        "/again" => "307 Temporary Redirect\r\nlocation: /again",
        "/page" => "302 Found\r\nlocation: /ok",
        "/elsewhere" => "307 Temporary Redirect\r\nlocation: https://other.example/ok",
        "/port" => "307 Temporary Redirect\r\nlocation: https://news.example:8443/ok",
        "/plain" => "307 Temporary Redirect\r\nlocation: http://news.example/ok",
        "/cut" => return None,
        _ => "404 Not Found",
    })
}

#[tokio::test]
async fn the_request_says_what_the_rfc_allows_and_nothing_else() {
    let server = Server::start().await;
    let (result, requests) = server.asked("/ok").await;

    assert_eq!(result, UnsubscribeResult::Requested);
    let [request] = &requests[..] else {
        panic!("one request: {requests:?}");
    };
    assert!(request.starts_with("post /ok http/1.1\r\n"));
    assert!(request.contains("content-type: application/x-www-form-urlencoded\r\n"));
    assert!(request.ends_with("\r\n\r\nList-Unsubscribe=One-Click"));
    for header in ["cookie:", "authorization:", "referer:", "user-agent:"] {
        assert!(!request.contains(header), "{request}");
    }

    let (result, requests) = server.asked("/moved").await;
    assert_eq!((result, requests.len()), (UnsubscribeResult::Requested, 2));
    assert!(requests[1].starts_with("post /ok ") && !requests[1].contains("cookie:"));
    assert!(requests[1].ends_with(BODY));
}

#[tokio::test]
async fn a_redirect_to_somebody_else_is_a_refusal() {
    let server = Server::start().await;
    for (path, asked) in [
        ("/nothing", 1),
        ("/page", 1),
        ("/elsewhere", 1),
        ("/port", 1),
        ("/plain", 1),
        ("/again", 1 + REDIRECTS),
    ] {
        let (result, requests) = server.asked(path).await;
        assert!(
            matches!(result, UnsubscribeResult::Refused { .. }),
            "{path}: {result:?}"
        );
        assert_eq!(requests.len(), asked, "{path}");
    }
}

#[tokio::test]
async fn a_request_that_may_have_arrived_is_told_from_one_that_did_not() {
    let server = Server::start().await;
    let (result, requests) = server.asked("/cut").await;
    assert!(
        matches!(result, UnsubscribeResult::Unclear { .. }),
        "{result:?}"
    );
    assert_eq!(requests.len(), 1);

    let nobody = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = nobody.local_addr().expect("an address");
    drop(nobody);
    let client = HttpsOneClick::build(Client::builder().resolve(HOST, address));
    let url = Url::parse("https://news.example/ok").expect("an address");
    let result = client.expect("a client").request(url).await;
    assert!(
        matches!(result, UnsubscribeResult::NotNow { .. }),
        "{result:?}"
    );
}

#[tokio::test]
async fn a_name_that_leads_into_the_local_network_is_refused() {
    // The hosts file of every system knows this name.
    let url = Url::parse("https://localhost/ok").expect("an address");
    let result = HttpsOneClick::new().expect("a client").request(url).await;
    let UnsubscribeResult::Refused { reason } = result else {
        panic!("{result:?}");
    };
    assert_eq!(reason, NotPublic.to_string());
}
