//! Time limits: how long a silent server is waited for.

use std::{
    io::{Error, ErrorKind, Result},
    pin::Pin,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{Context, Poll, ready},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    time::{Instant, Sleep, sleep},
};

/// How long the parts of a conversation with a server may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patience {
    /// Until the connection stands and the server has greeted.
    pub connect: Duration,
    /// For a login and for opening a folder.
    pub command: Duration,
    /// Without a single byte while an answer is due. A slow transfer that
    /// still moves is never cut.
    pub silence: Duration,
    /// After this time a silent watching connection has to prove that it lives.
    pub watch: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            command: Duration::from_secs(20),
            silence: Duration::from_secs(60),
            watch: Duration::from_secs(9 * 60),
        }
    }
}

/// How much of a download is here. Somebody else may look at it meanwhile.
#[derive(Debug, Clone, Default)]
pub struct Received(Arc<AtomicU64>);

impl Received {
    /// As it crosses the network, which is more than the file itself.
    pub fn bytes(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn add(&self, bytes: u64) {
        self.0.fetch_add(bytes, Ordering::Relaxed);
    }
}

/// What the owner of a connection can see and set while the protocol library
/// holds the stream itself.
#[derive(Debug, Clone, Default)]
pub(super) struct Line(Arc<LineState>);

#[derive(Debug, Default)]
struct LineState {
    received: AtomicU64,
    /// Whoever waits for what comes from now on.
    told: OnceLock<Received>,
    is_watching: AtomicBool,
}

impl Line {
    /// While an inbox is watched, silence is the normal state.
    pub fn set_watching(&self, is_watching: bool) {
        self.0.is_watching.store(is_watching, Ordering::Relaxed);
    }

    /// Counts what comes from now on for somebody else, too.
    pub fn tell(&self, received: Received) {
        // A connection serves one download.
        let _told = self.0.told.set(received);
    }

    fn receive(&self, bytes: u64) {
        self.0.received.fetch_add(bytes, Ordering::Relaxed);
        if let Some(told) = self.0.told.get() {
            told.add(bytes);
        }
    }

    /// Bytes received since the last call.
    pub fn take_received(&self) -> u64 {
        self.0.received.swap(0, Ordering::Relaxed)
    }
}

/// Ends a wait with an error when nothing has moved for too long.
///
/// It lies below TLS, so it counts what really crosses the network, and every
/// part of a large answer starts the clock again.
#[derive(Debug)]
pub(super) struct PatientStream<S> {
    inner: S,
    line: Line,
    silence: Duration,
    clock: Pin<Box<Sleep>>,
    /// Whether the clock runs. It starts with the first wait and not earlier,
    /// because a connection may rest between two commands.
    is_waiting: bool,
}

impl<S> PatientStream<S> {
    pub fn new(inner: S, line: Line, silence: Duration) -> Self {
        Self {
            inner,
            line,
            silence,
            clock: Box::pin(sleep(silence)),
            is_waiting: false,
        }
    }

    fn settle<T>(&mut self, context: &mut Context<'_>, polled: Poll<Result<T>>) -> Poll<Result<T>> {
        if polled.is_ready() || self.line.0.is_watching.load(Ordering::Relaxed) {
            self.is_waiting = false;
            return polled;
        }
        if !self.is_waiting {
            self.is_waiting = true;
            self.clock.as_mut().reset(Instant::now() + self.silence);
        }
        ready!(self.clock.as_mut().poll(context));
        self.is_waiting = false;
        Poll::Ready(Err(Error::new(
            ErrorKind::TimedOut,
            "the server fell silent",
        )))
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for PatientStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        let before = buffer.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(context, buffer);
        let received = (buffer.filled().len() - before) as u64;
        self.line.receive(received);
        self.settle(context, polled)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for PatientStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<Result<usize>> {
        let polled = Pin::new(&mut self.inner).poll_write(context, data);
        self.settle(context, polled)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        let polled = Pin::new(&mut self.inner).poll_flush(context);
        self.settle(context, polled)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}
