use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use gpui::{App, Context};
use letter_accounts::AccountId;
use letter_attention::PortError;
use letter_mail::{DraftId, Outgoing, OutgoingId};
use letter_spam::Verdict;
use rust_i18n::t;

use super::{Letter, Sending, Slot, formatting::format, goes_by_itself, leaves_soon};
use crate::{
    app::dispatch::{Dispatch, Leaves, is_unclear},
    session::{Page, Session},
};

/// A letter that somebody just sent and can still take back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recallable {
    pub id: OutgoingId,
    /// The first recipient, as the user knows them.
    pub to: String,
}

impl Session {
    /// Puts a letter into the outbox, where it waits until undo is over. Then
    /// `posted` runs; the editor keeps the text when it cannot be written down.
    pub fn post(
        &mut self,
        letter: Letter,
        slot: Slot,
        what: Sending,
        cx: &mut Context<Self>,
        posted: impl FnOnce(bool, &mut App) + 'static,
    ) {
        let account = self.account(&letter.account).cloned();
        let (Some(account), None) = (account, &self.writing.sending) else {
            return cx.defer(|cx| posted(false, cx));
        };
        self.writing.sending = Some(what.clone());
        let undo_time = self.settings.sending.undo_time();
        let answered = letter.answers.clone();
        let to = letter.draft.recipients().next();
        let to = to.map(|to| to.display_name().to_owned());
        let to = to.unwrap_or_default();
        let work = move |dispatch: &Dispatch| {
            let id = slot.save(dispatch, &letter)?;
            let leaves = letter.plan.map(Leaves::Planned);
            let leaves = leaves.unwrap_or_else(|| Leaves::At(Utc::now() + undo_time));
            let (letter, unsent) =
                dispatch.hand_over(&account, id, leaves, letter.follow_up, format)?;
            Ok((letter, leaves, unsent))
        };
        self.write_down(work, cx, move |session, waiting, cx| {
            session.writing.sending = None;
            let Some((id, leaves, unsent)) = waiting else {
                return cx.defer(|cx| posted(false, cx));
            };
            session.writing.unsent = unsent;
            session.call_for_letters(leaves.moment());
            if let Some(key) = answered {
                session.learn_wanted(&key);
            }
            cx.defer(|cx| posted(true, cx));
            session.reload(cx);
            match leaves {
                Leaves::Planned(plan) => session.confirm_plan(id, &to, plan, cx),
                Leaves::At(send_after) => {
                    session.writing.on_the_way.push((id, what));
                    session.offer_recall(Recallable { id, to }, send_after, undo_time, cx);
                }
            }
        });
    }

    /// Says until the undo time is over that the letter can come back.
    pub(super) fn offer_recall(
        &mut self,
        letter: Recallable,
        send_after: DateTime<Utc>,
        undo_time: Duration,
        cx: &mut Context<Self>,
    ) {
        self.show_leaving(cx);
        if undo_time.is_zero() {
            return;
        }
        let id = letter.id;
        self.keep_way_back(move |session, cx| {
            let is_early = Utc::now() < send_after;
            if is_early {
                session.recall(id, cx);
            }
            is_early
        });
        self.writing.recallable = Some(letter);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(undo_time).await;
            this.update(cx, |session, cx| session.end_recall(id, cx))
                .ok();
        })
        .detach();
        cx.notify();
    }

    /// The sign of a letter on its way takes the place of the last notice.
    fn show_leaving(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.watch_leaving(cx);
        cx.notify();
    }

    /// Ends the sign of a letter that is late, see `is_leaving`: between two
    /// attempts nothing else would draw the window.
    fn watch_leaving(&mut self, cx: &mut Context<Self>) {
        let now = Utc::now();
        let unsent = self.writing.unsent.iter().filter(|it| goes_by_itself(it));
        let ends = unsent.map(|letter| letter.content.send_after + PATIENCE);
        let end = ends.filter(|end| *end > now).min();
        self.writing.leaving = end.map(|end| {
            let rest = (end - now).to_std().unwrap_or_default();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(rest).await;
                this.update(cx, |session, cx| {
                    session.watch_leaving(cx);
                    cx.notify();
                })
                .ok();
            })
        });
    }

    fn end_recall(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        let writing = &mut self.writing;
        if writing
            .recallable
            .take_if(|letter| letter.id == id)
            .is_some()
        {
            self.show_standing(cx);
            cx.notify();
        }
    }

    /// Takes a letter out of the outbox and opens its draft again.
    pub fn recall(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        self.end_recall(id, cx);
        let letter = self.writing.unsent.iter().find(|letter| letter.id == id);
        match letter.map(|letter| letter.content.draft) {
            Some(Some(draft)) => self.open_draft(draft, cx),
            Some(None) => self.recall_undrafted(id, cx),
            None => self.inform(t!("outbox.too_late"), cx),
        }
    }

    /// Lets a letter go out now that waited for the user.
    pub fn release(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        // Of an unclear letter the draft may say something else by now.
        let mut unsent = self.writing.unsent.iter();
        let doubted = unsent.find(|letter| letter.id == id && is_unclear(letter));
        let again = doubted.and_then(|letter| {
            let account = self.account(&letter.content.account)?.clone();
            let follow_up = letter.content.follow_up.clone();
            Some((account, letter.content.draft?, follow_up))
        });
        let work = move |dispatch: &Dispatch| match again {
            Some((account, draft, follow_up)) => Ok(dispatch
                .hand_over(&account, draft, Leaves::At(Utc::now()), follow_up, format)?
                .1),
            None => {
                dispatch.post.release(id, Utc::now())?;
                Ok(dispatch.unsent()?)
            }
        };
        self.write_down(work, cx, |session, unsent, cx| {
            if let Some(unsent) = unsent {
                session.writing.unsent = unsent;
                session.show_leaving(cx);
            }
            session.call_for_letters(Utc::now());
        });
    }

    /// Sends a letter once more from the main address of its account, because
    /// the server does not let the user write as the other one.
    pub fn send_as_main(&mut self, id: OutgoingId, cx: &mut Context<Self>) {
        let mut unsent = self.writing.unsent.iter();
        let letter = unsent.find(|letter| letter.id == id).map(|it| &it.content);
        let draft = letter.and_then(|letter| letter.draft);
        let account = letter
            .and_then(|letter| self.account(&letter.account))
            .cloned();
        let (Some(draft), Some(account)) = (draft, account) else {
            return self.inform(t!("outbox.too_late"), cx);
        };
        let follow_up = letter.and_then(|letter| letter.follow_up.clone());
        let work = move |dispatch: &Dispatch| {
            dispatch.hold_back(draft)?;
            write_as_main(dispatch, draft, &account.id)?;
            let leaves = Leaves::At(Utc::now());
            let (_, unsent) = dispatch.hand_over(&account, draft, leaves, follow_up, format)?;
            Ok(unsent)
        };
        self.write_down(work, cx, |session, unsent, cx| {
            let Some(unsent) = unsent else {
                return;
            };
            session.writing.unsent = unsent;
            session.show_leaving(cx);
            session.call_for_letters(Utc::now());
        });
    }

    /// Notes what is still in the outbox, and says of letters written here that
    /// they are out.
    pub(in crate::session) fn note_unsent(
        &mut self,
        unsent: Vec<Outgoing>,
        cx: &mut Context<Self>,
    ) {
        let writing = &mut self.writing;
        let is_out = |id| unsent.iter().all(|letter| letter.id != id);
        let has_sent = writing.on_the_way.iter().any(|(id, _)| is_out(*id));
        writing.note(unsent);
        self.watch_leaving(cx);
        if has_sent {
            self.inform(t!("notice.sent"), cx);
        }
        cx.notify();
    }

    /// Whether an answer to the open thread is on its way.
    pub fn is_answering(&self) -> bool {
        let writing = &self.writing;
        let open = self.open_messages().first().map(|open| &open.thread_key);
        let on_the_way = writing.on_the_way.iter().map(|(_, what)| what);
        writing
            .sending
            .iter()
            .chain(on_the_way)
            .any(|what| matches!(what, Sending::Answer { thread, .. } if Some(thread) == open))
    }

    /// Answering a message shows that it is wanted. Few people press
    /// "Not spam", and the filter needs both kinds.
    fn learn_wanted(&self, key: &letter_attention::MessageKey) {
        let services = self.services.clone();
        let key = key.clone();
        self.services.runtime.spawn_blocking(move || {
            let learnt = services.store.ids_of(&key).and_then(|ids| {
                let id = ids.first().copied();
                id.map(|id| services.store.message(id)).transpose()
            });
            let learnt = learnt.map_err(anyhow::Error::from).and_then(|message| {
                let message = message.filter(|message| !message.outgoing);
                match message {
                    Some(message) => Ok(services.spam.learn(&message, Verdict::Wanted)?),
                    None => Ok(()),
                }
            });
            if let Err(error) = learnt {
                tracing::warn!(%error, "the filter did not learn from an answer");
            }
        });
    }

    /// Leaves the page of the composer once its letter is written down.
    pub fn close_composer(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Compose {
            self.show_home(cx);
        }
    }
}

fn write_as_main(dispatch: &Dispatch, id: DraftId, account: &AccountId) -> anyhow::Result<()> {
    let stored = dispatch.drafts.open(id)?;
    let stored = stored.ok_or_else(|| PortError::NotFound("the draft".into()))?;
    let mut draft = stored.content;
    // They are stored apart and stay as they are.
    draft.take_files();
    draft.from = None;
    dispatch.drafts.save(id, Utc::now(), account, &draft)?;
    Ok(())
}

/// Whether a letter should be at its server in a moment: nobody can take it
/// back any more, and no line says yet that it waits.
pub fn is_leaving(letter: &Outgoing, now: DateTime<Utc>) -> bool {
    let since = letter.content.send_after;
    leaves_soon(letter) && since <= now && now < since + PATIENCE
}

/// So long a letter may stay in the outbox before a line says that it waits.
pub(super) const PATIENCE: TimeDelta = TimeDelta::minutes(1);
