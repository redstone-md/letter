//! A web server on this computer that behaves as badly as a test asks for.

use std::{
    collections::HashMap,
    convert::Infallible,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use futures::{StreamExt, stream};
use http_body_util::{BodyExt, Full, StreamBody, combinators::BoxBody};
use hyper::{
    Request, Response, StatusCode, body::Bytes, body::Frame, body::Incoming, header,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;

#[derive(Clone)]
pub enum Reply {
    Content(Vec<u8>),
    /// A list of releases, or 304 for whoever knows its mark.
    Marked(Vec<u8>, String),
    /// Status, and one more header.
    Refusal(u16, &'static str, String),
    /// The same piece without an end.
    Endless,
    Redirect(String),
}

#[derive(Default)]
struct Desk {
    replies: Mutex<HashMap<String, Reply>>,
    /// Path and headers of every request.
    requests: Mutex<Vec<String>>,
}

pub struct Server {
    desk: Arc<Desk>,
    pub address: String,
}

impl Server {
    pub async fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("a free port");
        let port = listener.local_addr().expect("an address").port();
        let desk = Arc::new(Desk::default());
        tokio::spawn(listen(listener, desk.clone()));
        Self {
            desk,
            address: format!("http://127.0.0.1:{port}/owner/letter"),
        }
    }

    pub fn put(&self, path: &str, reply: Reply) {
        let path = path.to_owned();
        self.desk
            .replies
            .lock()
            .expect("replies")
            .insert(path, reply);
    }

    pub fn requests(&self) -> Vec<String> {
        self.desk.requests.lock().expect("requests").clone()
    }
}

async fn listen(listener: TcpListener, desk: Arc<Desk>) {
    while let Ok((stream, _)) = listener.accept().await {
        let desk = desk.clone();
        tokio::spawn(async move {
            let service = service_fn(|request: Request<Incoming>| {
                let response = answer(&desk, &request);
                async move { Ok::<_, Infallible>(response) }
            });
            // A client that hangs up in the middle is what some tests want.
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
}

fn answer(desk: &Desk, request: &Request<Incoming>) -> Response<BoxBody<Bytes, Infallible>> {
    let mut headers: Vec<_> = request
        .headers()
        .iter()
        .filter(|(name, _)| *name != header::HOST)
        .map(|(name, value)| format!("{name}: {}", value.to_str().unwrap_or("?")))
        .collect();
    headers.sort();
    desk.requests.lock().expect("requests").push(format!(
        "{} {}",
        request.uri(),
        headers.join(", ")
    ));

    let full = |content: Vec<u8>| Full::new(Bytes::from(content)).boxed();
    let reply = desk
        .replies
        .lock()
        .expect("replies")
        .get(request.uri().path())
        .cloned();
    let builder = Response::builder();
    let response = match reply {
        None => builder
            .status(StatusCode::NOT_FOUND)
            .body(full(b"nothing here".to_vec())),
        Some(Reply::Content(content)) => builder.body(full(content)),
        Some(Reply::Marked(content, mark)) => {
            let known = request.headers().get(header::IF_NONE_MATCH);
            let is_known = known.is_some_and(|it| it.as_bytes() == mark.as_bytes());
            let builder = builder.header(header::ETAG, mark);
            if is_known {
                builder
                    .status(StatusCode::NOT_MODIFIED)
                    .body(full(Vec::new()))
            } else {
                builder.body(full(content))
            }
        }
        Some(Reply::Refusal(status, name, value)) => builder
            .status(status)
            .header(name, value)
            .body(full(Vec::new())),
        Some(Reply::Redirect(to)) => builder
            .status(StatusCode::FOUND)
            .header(header::LOCATION, to)
            .body(full(Vec::new())),
        Some(Reply::Endless) => {
            let piece = stream::repeat(Bytes::from_static(&[7; 4096]));
            let body = StreamBody::new(piece.map(|piece| Ok(Frame::data(piece))));
            builder.body(BodyExt::boxed(body))
        }
    };
    response.expect("a response")
}
