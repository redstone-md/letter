//! Ends a run early. The report is still written then.

use rust_i18n::t;
use tokio::sync::oneshot;

use super::say;

/// Listens from now on. The result ends when the user has had enough.
///
/// It listens on a task of its own: once a program has asked for Ctrl+C, the
/// system no longer ends it, not even while the last report is written.
pub fn asked() -> impl Future<Output = ()> {
    let (tell, told) = oneshot::channel();
    tokio::spawn(async move {
        tokio::select! {
            () = interrupted() => {}
            () = ended_from_outside() => {}
        }
        say(&t!("dry_run.console.stopping"));
        // Reading may have ended by itself meanwhile.
        let _late = tell.send(());
        // Whoever presses it again does not want to wait. The next run cleans up.
        interrupted().await;
        std::process::exit(130);
    });
    async {
        if told.await.is_err() {
            std::future::pending().await
        }
    }
}

async fn interrupted() {
    if tokio::signal::ctrl_c().await.is_err() {
        // Without a console there is nobody to press it.
        std::future::pending::<()>().await;
    }
}

/// The terminal was closed, or the system goes down. A copy of the mail must
/// not stay behind, nor a report that says it still grows.
#[cfg(unix)]
async fn ended_from_outside() {
    use tokio::signal::unix::{SignalKind, signal};

    let signals = (
        signal(SignalKind::hangup()),
        signal(SignalKind::terminate()),
    );
    let (Ok(mut hangup), Ok(mut terminate)) = signals else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = hangup.recv() => {}
        _ = terminate.recv() => {}
    }
}

/// Windows ends the program five seconds after its console was closed, which
/// is mostly enough for the report. The next run deletes what is left.
#[cfg(windows)]
async fn ended_from_outside() {
    use tokio::signal::windows::{ctrl_close, ctrl_shutdown};

    let (Ok(mut close), Ok(mut shutdown)) = (ctrl_close(), ctrl_shutdown()) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = close.recv() => {}
        _ = shutdown.recv() => {}
    }
}

#[cfg(not(any(unix, windows)))]
async fn ended_from_outside() {
    std::future::pending().await
}
