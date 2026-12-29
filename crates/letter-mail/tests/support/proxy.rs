use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, copy},
    net::{TcpListener, TcpStream},
    sync::watch,
    time::sleep,
};

/// How the line behaves on the way from the server to the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Open,
    /// Connections stand, but nothing comes any more.
    Silent,
    /// So many bytes every 100 ms.
    Slow(usize),
}

/// A line to a server that can fall silent, slow down or break.
pub struct Proxy {
    pub port: u16,
    line: watch::Sender<Line>,
    /// Bytes until every connection breaks once.
    allowance: Arc<Mutex<Option<u64>>>,
    /// Further connections are closed without a word.
    most: Arc<AtomicUsize>,
}

impl Proxy {
    pub async fn before(server: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let line = watch::Sender::new(Line::Open);
        let allowance = Arc::new(Mutex::new(None));
        let (state, left) = (line.subscribe(), allowance.clone());
        let most = Arc::new(AtomicUsize::new(usize::MAX));
        let (allowed, open) = (most.clone(), Arc::new(()));
        tokio::spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                if Arc::strong_count(&open) > allowed.load(Ordering::Relaxed) {
                    continue;
                }
                let (state, left, open) = (state.clone(), left.clone(), open.clone());
                tokio::spawn(async move {
                    let _open = open;
                    carry(client, server, state, left).await;
                });
            }
        });
        Self {
            port,
            line,
            allowance,
            most,
        }
    }

    /// From now on closes every connection beyond so many without a word.
    pub fn allow(&self, connections: usize) {
        self.most.store(connections, Ordering::Relaxed);
    }

    pub fn fall_silent(&self) {
        self.line.send_replace(Line::Silent);
    }

    pub fn slow_down(&self, bytes_per_tick: usize) {
        self.line.send_replace(Line::Slow(bytes_per_tick));
    }

    pub fn recover(&self) {
        self.line.send_replace(Line::Open);
    }

    /// Breaks the connection that carries the last of these bytes.
    pub fn break_after(&self, bytes: u64) {
        *self.allowance.lock().expect("the allowance") = Some(bytes);
    }

    pub fn has_broken(&self) -> bool {
        self.allowance.lock().expect("the allowance").is_none()
    }
}

async fn carry(
    client: TcpStream,
    server: u16,
    mut line: watch::Receiver<Line>,
    allowance: Arc<Mutex<Option<u64>>>,
) {
    let Ok(server) = TcpStream::connect(("127.0.0.1", server)).await else {
        return;
    };
    let (mut from_client, mut to_client) = client.into_split();
    let (mut from_server, mut to_server) = server.into_split();
    let upwards = async { copy(&mut from_client, &mut to_server).await.map(drop) };
    let downwards = async {
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let state = *line.borrow_and_update();
            let size = match state {
                Line::Slow(size) => {
                    sleep(Duration::from_millis(100)).await;
                    size.min(buffer.len())
                }
                Line::Open => buffer.len(),
                Line::Silent => {
                    line.changed().await.ok();
                    continue;
                }
            };
            let read = tokio::select! {
                read = from_server.read(&mut buffer[..size]) => read?,
                _ = line.changed() => continue,
            };
            if read == 0 || is_used_up(&allowance, read as u64) {
                return Ok::<_, std::io::Error>(());
            }
            to_client.write_all(&buffer[..read]).await?;
        }
    };
    tokio::select! {
        _ = upwards => {}
        _ = downwards => {}
    }
}

fn is_used_up(allowance: &Mutex<Option<u64>>, bytes: u64) -> bool {
    let mut left = allowance.lock().expect("the allowance");
    match *left {
        Some(rest) if rest <= bytes => {
            *left = None;
            true
        }
        Some(rest) => {
            *left = Some(rest - bytes);
            false
        }
        None => false,
    }
}
