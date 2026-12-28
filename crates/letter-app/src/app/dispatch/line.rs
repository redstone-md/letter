use std::{sync::mpsc, thread};

use tokio::sync::oneshot;

type Act = Box<dyn FnOnce() + Send>;

/// Carries out what the user does in the order in which it was done. So an act
/// that is taken back at once is always written down before its undo, and the
/// interface waits for neither.
pub struct Line(mpsc::Sender<Act>);

impl Line {
    pub fn new() -> std::io::Result<Self> {
        let (acts, inbox) = mpsc::channel::<Act>();
        thread::Builder::new()
            .name("acts".into())
            .spawn(move || inbox.into_iter().for_each(|act| act()))?;
        Ok(Self(acts))
    }

    /// The answer comes when the act and all before it are done. It is carried
    /// out also when nobody waits for the answer.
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
