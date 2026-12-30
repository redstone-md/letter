//! What the caretaker does after a file was found damaged.

use super::{Caretaker, Desk, DeskEvent};

impl Caretaker {
    pub(super) async fn relearn(&mut self) {
        let Some(last) = self.relearnt else {
            return;
        };
        let next = self.crew.blocking(move |desk| desk.relearn(last)).await;
        self.relearnt = next.flatten();
    }

    /// Goes on with an empty file, which the servers fill again.
    pub(super) async fn mend(&mut self) {
        if self.crew.blocking(|desk| Ok(desk.store.mend()?)).await == Some(true) {
            self.crew.tell(DeskEvent::MailLost);
            self.put_back_kept().await;
        }
    }

    /// Learns from the mail what a copy does not know.
    pub(super) async fn learn_anew(&mut self) {
        self.relearnt = self.crew.blocking(Desk::begin_relearning).await.flatten();
        self.put_back_kept().await;
        self.check().await;
    }

    /// Goes back to a copy of the cases, and learns from the mail what the
    /// copy does not know.
    pub(super) async fn mend_work(&mut self) {
        let mended = self.crew.blocking(|desk| Ok(desk.work.mend())).await;
        match mended {
            Some(Ok(Some(recovery))) => {
                self.is_work_broken = false;
                self.crew.tell(DeskEvent::WorkDamaged(Some(recovery)));
                self.learn_anew().await;
            }
            Some(Err(error)) if !self.is_work_broken => {
                tracing::error!(%error, "no copy of the cases can be opened");
                self.is_work_broken = true;
                self.crew.tell(DeskEvent::WorkDamaged(None));
            }
            _ => {}
        }
    }
}
