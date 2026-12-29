use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
};

use tokio::sync::oneshot;

type Act = Box<dyn FnOnce() + Send>;

/// An act that broke off. Those after it are carried out all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Letter broke off an act")]
pub struct ActLost;

/// Carries out what the user does in the order in which it was done. So an act
/// that is taken back at once is always written down before its undo, and the
/// interface waits for neither.
pub struct Line(mpsc::Sender<Act>);

impl Line {
    pub fn new() -> std::io::Result<Self> {
        let (acts, inbox) = mpsc::channel::<Act>();
        thread::Builder::new().name("acts".into()).spawn(move || {
            for act in inbox {
                // Everything the user does is written down by this thread,
                // so one fault in it must not be the end of it.
                if catch_unwind(AssertUnwindSafe(act)).is_err() {
                    tracing::error!("an act of the user broke off");
                }
            }
        })?;
        Ok(Self(acts))
    }

    /// The answer comes when the act and all before it are done. It is carried
    /// out also when nobody waits for the answer. There is none when it broke
    /// off, see `ActLost`.
    pub fn add<T: Send + 'static>(
        &self,
        act: impl FnOnce() -> T + Send + 'static,
    ) -> oneshot::Receiver<T> {
        let (done, answer) = oneshot::channel();
        let act = move || {
            let _nobody_waits = done.send(act());
        };
        // The thread ends only with this value.
        let _ended = self.0.send(Box::new(act));
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_act_that_breaks_off_does_not_end_the_line() {
        let line = Line::new().expect("a line");
        let broken = line.add(|| panic!("a fault in the program"));
        let next = line.add(|| 1);
        assert!(broken.await.is_err());
        assert_eq!(next.await, Ok(1));
    }
}
