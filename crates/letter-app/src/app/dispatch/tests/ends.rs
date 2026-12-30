//! What is left to do when something ended while nobody looked.

use letter_mail::{
    ItemOutcome, JobId, JobLog, OutboxLog, OutgoingState, SendResult, StepResult, StepState,
};

use super::*;

impl Bench {
    /// The server answers the next command with this for every message.
    fn answer(&self, outcome: ItemOutcome) {
        let later = Utc::now() + chrono::TimeDelta::hours(1);
        let step = JobLog::take(self.work.as_ref(), &account().id, later);
        let step = step.expect("the jobs").expect("a step");
        let result = StepResult {
            state: StepState::Done,
            uid_validity_after: None,
            error: None,
            items: step.content.items.iter().map(|_| (outcome, None)).collect(),
        };
        JobLog::finish(self.work.as_ref(), step.id, &result).expect("noted");
    }

    /// The program starts again on the same files.
    fn restart(&mut self) {
        let (store, work) = (self.store.clone(), self.work.clone());
        self.dispatch = Dispatch::new(store, work).expect("a dispatch");
    }

    /// The connection ends after the text and before the answer.
    fn lose_answer(&self) {
        let now = Utc::now();
        let letter = OutboxLog::take(self.work.as_ref(), now)
            .expect("the outbox")
            .expect("a letter");
        let reason = "the connection ended".to_owned();
        let result = SendResult::Unclear { reason };
        let rfc_id = &letter.content.mail.rfc_id;
        OutboxLog::finish(self.work.as_ref(), rfc_id, now, &result, now).expect("noted");
    }

    fn waiting(&self, draft: DraftId) -> letter_mail::Outgoing {
        let letter = self.dispatch.letter_of(draft).expect("the outbox");
        letter.expect("a letter that waits")
    }

    fn send_again(&self, draft: DraftId, change: impl FnOnce(&mut Draft)) -> OutgoingId {
        let sent = self
            .dispatch
            .hand_over(&account(), draft, Leaves::At(Utc::now()), None, change);
        sent.expect("handed over").0
    }
}

#[tokio::test]
async fn a_wish_stays_until_it_is_carried_out() {
    let mut bench = Bench::new();
    let (_, letter) = bench.send();
    let (store, work) = (bench.store.clone(), bench.work.clone());
    LocalPost { store, work }.empty().await.expect("sent");
    let first = bench.dispatch.settle_sent().expect("settled");
    assert!(first[0].is_new);

    bench.restart();
    let again = bench.dispatch.settle_sent().expect("settled");
    assert_eq!(again[0].follow_up.as_deref(), Some("close:7"));
    assert!(!again[0].is_new, "its draft went the first time");

    bench.dispatch.followed_up(letter).expect("noted");
    assert!(bench.dispatch.settle_sent().expect("settled").is_empty());
}

#[tokio::test]
async fn a_draft_that_somebody_writes_in_outlives_its_letter() {
    let bench = Bench::new();
    let (draft, _) = bench.send();
    bench.dispatch.drafts.open(draft).expect("open");
    let (store, work) = (bench.store.clone(), bench.work.clone());
    LocalPost { store, work }.empty().await.expect("sent");
    let sent = bench.dispatch.settle_sent().expect("settled");
    assert!(sent[0].is_open);
    assert_eq!(bench.work.drafts().expect("the drafts").len(), 1);
}

#[test]
fn an_unclear_letter_stays_unclear_until_it_is_sent_again() {
    let bench = Bench::new();
    let (draft, letter) = bench.send();
    bench.lose_answer();
    let first = bench.waiting(draft);

    bench.dispatch.set_aside(draft).expect("opened");
    bench.dispatch.drafts.close(draft);
    assert_eq!(bench.waiting(draft).state, OutgoingState::Unclear);

    // The same text goes out under the same name.
    assert_eq!(bench.send_again(draft, |_| {}), letter);
    let again = bench.waiting(draft);
    assert_eq!(again.content.mail.rfc_id, first.content.mail.rfc_id);
    assert_eq!(again.state, OutgoingState::Held);

    // Undo leads back to the doubt, also after another text was sent.
    bench.dispatch.set_aside(draft).expect("undone");
    let other = bench.send_again(draft, |draft| draft.body.push_str(" Thank you."));
    assert_eq!(other, letter);
    let changed = bench.waiting(draft).content.mail.rfc_id;
    assert_ne!(changed, first.content.mail.rfc_id);
    bench.dispatch.set_aside(draft).expect("undone");
    assert_eq!(bench.waiting(draft).state, OutgoingState::Unclear);

    // Nobody is asked about a draft in the bin, and its undo brings the doubt.
    let drafts = &bench.dispatch.drafts;
    drafts.close(draft);
    drafts.discard(draft, Utc::now()).expect("thrown away");
    assert!(bench.dispatch.unsent().expect("the outbox").is_empty());
    assert!(drafts.restore(draft).expect("restored"));
    assert_eq!(bench.waiting(draft).state, OutgoingState::Unclear);
}

#[test]
fn a_refusal_is_told_after_a_restart_and_once() {
    let mut bench = Bench::new();
    let id = bench.receive();
    let seen = MailChange::Seen(true);
    let written = bench.dispatch.change(seen, &[id], "").expect("marked");
    let later = Utc::now() + letter_mail::Jobs::KEY_HOLD * 2;
    let step = JobLog::take(bench.work.as_ref(), &account().id, later);
    let step = step.expect("the jobs").expect("a step");
    let refused = StepResult {
        state: StepState::Failed,
        uid_validity_after: None,
        error: Some("the folder is read only".into()),
        items: vec![(ItemOutcome::Refused, None)],
    };
    JobLog::finish(bench.work.as_ref(), step.id, &refused).expect("noted");

    bench.restart();
    let told = |bench: &Bench| -> Vec<JobId> {
        let refusals = bench.dispatch.refusals().expect("the refusals");
        refusals.into_iter().map(|refusal| refusal.job).collect()
    };
    assert_eq!(told(&bench), written.jobs);
    assert!(told(&bench).is_empty(), "another worker asks as well");
    bench.dispatch.told_of(&written.jobs).expect("noted");
    bench.restart();
    assert!(told(&bench).is_empty());
}

#[test]
fn undo_does_not_promise_what_was_deleted_for_ever() {
    let bench = Bench::new();
    let ids = [
        bench.receive(),
        bench.receive_as("2@host-nord.example"),
        bench.receive_as("3@host-nord.example"),
    ];
    let trash = MailChange::Move(FolderRole::Trash);
    let moved = bench.dispatch.change(trash, &ids, "").expect("moved");
    bench.answer(ItemOutcome::Done);
    let deleted = bench.dispatch.change(MailChange::Delete, &ids[..1], "");
    deleted.expect("deleted");
    bench.answer(ItemOutcome::Done);

    let undone = bench.dispatch.undo(&moved.jobs).expect("undone");
    let returned = bench.dispatch.returned(&undone.jobs).expect("counted");
    assert_eq!(returned, Returned { back: 2, erased: 1 });

    // The others left the trash without Letter, which only the server knows.
    bench.answer(ItemOutcome::Gone);
    let told = bench.dispatch.refusals().expect("the refusals");
    let told: Vec<_> = told.iter().map(|it| (it.count, it.missed)).collect();
    assert_eq!(told, [(0, 2)]);
}
