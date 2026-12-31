use std::{
    convert::Infallible,
    io,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener as StdListener},
    sync::Arc,
};

use bytes::Bytes;
use http_body_util::Full;
use hyper::{Request, Response, StatusCode, body::Incoming, header, service::service_fn};
use hyper_util::rt::TokioIo;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::mpsc,
};
use url::form_urlencoded;

/// What the browser shows once Letter has its answer.
#[derive(Debug, Clone, Default)]
pub struct BrowserPages {
    pub accepted: String,
    pub refused: String,
}

/// The answer of the sign-in page.
#[derive(Debug, Default)]
pub struct Answer {
    pub code: Option<String>,
    /// The code of an error, such as `access_denied`.
    pub error: String,
    /// The same in the words of the service, if it has any.
    pub reason: String,
}

/// Waits on this computer for the browser to come back.
#[derive(Debug)]
pub struct CallbackListener {
    sockets: Vec<StdListener>,
    port: u16,
}

impl CallbackListener {
    pub fn bind() -> io::Result<Self> {
        let first = StdListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = first.local_addr()?.port();
        let mut sockets = vec![first];
        // Browsers may try `localhost` over IPv6 first. Without IPv6, or with
        // the port taken there, they go on to the first address.
        sockets.extend(StdListener::bind(SocketAddr::from((
            Ipv6Addr::LOCALHOST,
            port,
        ))));
        for socket in &sockets {
            socket.set_nonblocking(true)?;
        }
        Ok(Self { sockets, port })
    }

    /// Microsoft accepts any port, but only with this exact host.
    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    /// Returns the first answer that carries `state`. Anything else that
    /// arrives, from a browser or another program, is ignored.
    pub async fn answer(self, state: &str, pages: BrowserPages) -> io::Result<Answer> {
        let (answers, mut inbox) = mpsc::channel(1);
        let desk = Arc::new(Desk {
            state: state.to_owned(),
            pages,
            answers,
        });
        // Dropping the set closes the port.
        let mut tasks = tokio::task::JoinSet::new();
        for socket in self.sockets {
            tasks.spawn(listen(TcpListener::from_std(socket)?, desk.clone()));
        }
        drop(desk);
        let (answer, shown) = inbox
            .recv()
            .await
            .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
        // The page must reach the browser before the port closes.
        shown.await.ok();
        Ok(answer)
    }
}

type Delivery = (Answer, tokio::sync::oneshot::Receiver<()>);

struct Desk {
    state: String,
    pages: BrowserPages,
    answers: mpsc::Sender<Delivery>,
}

async fn listen(listener: TcpListener, desk: Arc<Desk>) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(serve(stream, desk.clone()));
    }
}

/// Serves one connection with one request.
async fn serve(stream: TcpStream, desk: Arc<Desk>) {
    let (sent, shown) = tokio::sync::oneshot::channel::<()>();
    let shown = std::sync::Mutex::new(Some(shown));
    let service = service_fn(|request: Request<Incoming>| {
        let answer = desk.read(&request);
        let page = desk.page(answer.as_ref());
        if let Some(answer) = answer
            && let Some(shown) = shown.lock().ok().and_then(|mut shown| shown.take())
        {
            desk.answers.try_send((answer, shown)).ok();
        }
        async move { Ok::<_, Infallible>(page) }
    });
    let served = hyper::server::conn::http1::Builder::new()
        .keep_alive(false)
        .serve_connection(TokioIo::new(stream), service)
        .await;
    if let Err(error) = served {
        tracing::debug!(%error, "a browser connection failed");
    }
    drop(sent);
}

impl Desk {
    fn read(&self, request: &Request<Incoming>) -> Option<Answer> {
        let mut answer = Answer::default();
        let mut state = None;
        let query = request.uri().query()?;
        for (name, value) in form_urlencoded::parse(query.as_bytes()) {
            match name.as_ref() {
                "state" => state = Some(value.into_owned()),
                "code" => answer.code = Some(value.into_owned()),
                "error" => answer.error = value.into_owned(),
                "error_description" => answer.reason = value.into_owned(),
                _ => {}
            }
        }
        (state.as_ref() == Some(&self.state)).then_some(answer)
    }

    fn page(&self, answer: Option<&Answer>) -> Response<Full<Bytes>> {
        let (status, text) = match answer {
            Some(answer) if answer.code.is_some() => (StatusCode::OK, &self.pages.accepted),
            Some(_) => (StatusCode::OK, &self.pages.refused),
            None => (StatusCode::NOT_FOUND, &String::new()),
        };
        let mut page = Response::new(Full::new(Bytes::from(
            include_str!("page.html").replace("{text}", text),
        )));
        *page.status_mut() = status;
        let headers = page.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("text/html; charset=utf-8"),
        );
        // The address of this page holds the code.
        headers.insert(
            header::REFERRER_POLICY,
            header::HeaderValue::from_static("no-referrer"),
        );
        page
    }
}
