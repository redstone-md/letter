//! What the caretaker does when an account has news.

use letter_accounts::AccountId;

use super::{Caretaker, DeskEvent};

impl Caretaker {
    /// Undecided mail may be clear now.
    pub(super) async fn judge_anew(&self, id: AccountId) {
        let account = id.clone();
        self.crew
            .blocking(move |desk| desk.repair.doubt(&account))
            .await;
        let crew = self.crew.clone();
        tokio::spawn(async move { crew.prove_one(&id).await });
    }

    pub(super) async fn look_at(&self, id: AccountId) {
        let account = id.clone();
        let is_lost = self
            .crew
            .blocking(move |desk| desk.confirm_losses(&account));
        if is_lost.await == Some(true) {
            self.crew.tell(DeskEvent::Changed);
        }
        let accounts = self.crew.accounts.clone();
        let learnt = self
            .crew
            .blocking(move |desk| {
                desk.troubles.was_read(id.clone());
                desk.learn(&accounts, &id)
            })
            .await;
        for account in learnt.unwrap_or_default() {
            self.crew.tell(DeskEvent::Learnt(Box::new(account)));
        }
    }
}
