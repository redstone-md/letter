//! Leaving a newsletter. Nothing goes out before the user pressed the button of
//! the sheet that shows what will be sent.

use std::time::Duration;

use chrono::Utc;
use gpui::Context;
use letter_accounts::AccountId;
use letter_attention::{DecisionId, Standing, Target, read_records};
use letter_core::MessageContent;
use letter_mail::{
    MailStore, MessageId, Newsletter, Unsubscribe, UnsubscribeId, UnsubscribeOffers,
    UnsubscribeResult, UnsubscribeState,
};
use rust_i18n::t;

use crate::{
    app::{dispatch::Dispatch, triage::Consent},
    areas,
    mail::questions::Question,
    session::Session,
};

/// So long the request waits after the click.
pub const LEAVING_TIME: Duration = Duration::from_secs(10);

/// `Session::area::<Newsletters>()`.
#[derive(Default)]
struct Newsletters {
    /// The newest first. `None` until they were read for the first time.
    wishes: Option<Vec<Unsubscribe>>,
}

/// What the sheet asks about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeavingOffer {
    pub message: MessageId,
    pub who: String,
    pub ways: UnsubscribeOffers,
    /// What becomes quiet with it.
    target: Target,
    /// The user wanted to leave it before.
    pub former: Option<Unsubscribe>,
}

enum Found {
    Offer(Box<LeavingOffer>),
    NotProven,
    NoWay,
}

impl Found {
    fn read(store: &MailStore, dispatch: &Dispatch, id: MessageId) -> anyhow::Result<Self> {
        let (mail, content) = (store.message(id)?, store.content(id)?);
        let ways = UnsubscribeOffers::of(&content.bulk);
        let newsletter = Newsletter::of(&mail.account, &content);
        let Some(newsletter) = newsletter.filter(|_| !mail.outgoing && !ways.is_empty()) else {
            return Ok(Self::NoWay);
        };
        let facts = read_records(&store.facts(id)?).facts;
        if facts.is_none_or(|facts| facts.sender.standing != Standing::Proven) {
            return Ok(Self::NotProven);
        }
        let sender = mail.from.email.to_lowercase();
        Ok(Self::Offer(Box::new(LeavingOffer {
            message: id,
            who: mail.from.display_name().to_owned(),
            ways,
            target: match content.bulk.list_id {
                Some(list) => Target::Newsletter(list),
                None => Target::Sender(sender),
            },
            former: dispatch.unsubscriber.wish_about(&newsletter)?,
        })))
    }
}

impl Session {
    /// U: shows what would be sent to leave the newsletter of the open mail or
    /// of the group.
    pub fn ask_to_leave_current(&mut self, cx: &mut Context<Self>) {
        let group = areas::of(self.page).map(|area| area.current_group(self));
        let newest = group.and_then(|group| group.first().copied());
        if let Some(id) = newest.or_else(|| self.current_message()) {
            self.ask_to_leave(id, cx);
        }
    }

    pub fn ask_to_leave(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let (store, dispatch) = (self.services.store.clone(), self.services.dispatch.clone());
        let read = spawn_on(self, move || Found::read(&store, &dispatch, id));
        self.run(read, cx, |session, found, cx| match found {
            Some(Found::Offer(offer)) => session.put_question(Question::Leave(offer), cx),
            Some(Found::NotProven) => session.inform(t!("newsletters.not_proven"), cx),
            Some(Found::NoWay) => session.inform(t!("newsletters.no_way"), cx),
            None => {}
        });
    }

    /// The word of the user. The request waits for the end of the undo time,
    /// and the newsletter is quiet from now on.
    pub fn leave_newsletter(&mut self, offer: LeavingOffer, cx: &mut Context<Self>) {
        let (desk, groups) = (self.services.desk.clone(), self.groups_after());
        let LeavingOffer {
            message,
            who,
            target,
            former,
            ..
        } = offer;
        let work = move |dispatch: &Dispatch| {
            let unsubscriber = &dispatch.unsubscriber;
            if let Some(former) = former {
                unsubscriber.forget(&former.content.newsletter)?;
            }
            // The offer was only made because the sender is proven.
            let wish = unsubscriber.ask(message, true, Utc::now() + LEAVING_TIME)?;
            let agreed = desk.decisions.agree(&Consent::Newsletter(target), None);
            if agreed.is_err() {
                unsubscriber.take_back(wish.id)?;
            }
            Ok((wish.id, agreed?, unsubscriber.wishes()?, groups()))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let Some((wish, decision, wishes, groups)) = done else {
                return;
            };
            session.note_wishes(wishes, cx);
            session.show_groups_after(groups);
            session.renew_newsletters(cx);
            session.keep_way_back(move |session, cx| {
                session.stay_with_newsletter(wish, decision, cx);
                true
            });
            let words = t!(
                "newsletters.leaving",
                who = who,
                seconds = LEAVING_TIME.as_secs()
            );
            session.confirm_for(LEAVING_TIME, words, cx);
            session.reload(cx);
            session.reload_board(cx);
        });
    }

    /// Takes back both the request and the quiet. A request that is out stays
    /// out, and the user is told.
    fn stay_with_newsletter(
        &mut self,
        wish: UnsubscribeId,
        decision: DecisionId,
        cx: &mut Context<Self>,
    ) {
        self.forget_wish(wish, cx, move |session, is_early, cx| {
            let words = if is_early {
                t!("newsletters.taken_back")
            } else {
                t!("newsletters.too_late")
            };
            session.undo_decisions(vec![decision], words.into_owned(), cx);
        });
    }

    /// The answer "no" to the question after a restart.
    pub fn drop_wish(&mut self, wish: UnsubscribeId, cx: &mut Context<Self>) {
        self.forget_wish(wish, cx, |session, _, cx| {
            session.inform(t!("newsletters.dropped"), cx);
        });
    }

    fn forget_wish(
        &mut self,
        wish: UnsubscribeId,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, bool, &mut Context<Self>) + 'static,
    ) {
        let work = move |dispatch: &Dispatch| {
            let unsubscriber = &dispatch.unsubscriber;
            Ok((unsubscriber.take_back(wish)?, unsubscriber.wishes()?))
        };
        self.write_down(work, cx, move |session, done, cx| {
            if let Some((is_early, wishes)) = done {
                session.note_wishes(wishes, cx);
                finish(session, is_early, cx);
            }
        });
    }

    /// Shows once more what would be sent, before the question after a restart
    /// is answered. Without the mail there is nothing to show but the question.
    pub fn ask_again(&mut self, wish: UnsubscribeId, cx: &mut Context<Self>) {
        let key = self.wishes().iter().find(|it| it.id == wish);
        let Some(key) = key.map(|it| it.content.message.clone()) else {
            return;
        };
        let store = self.services.store.clone();
        let read = spawn_on(self, move || Ok(store.ids_of(&key)?.first().copied()));
        self.run(read, cx, move |session, message, cx| match message {
            Some(Some(id)) => session.ask_to_leave(id, cx),
            Some(None) => session.confirm_wish(wish, cx),
            None => {}
        });
    }

    /// The answer "yes" to the question after a restart.
    pub fn confirm_wish(&mut self, wish: UnsubscribeId, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| {
            dispatch.unsubscriber.confirm(wish)?;
            Ok(dispatch.unsubscriber.wishes()?)
        };
        self.write_down(work, cx, |session, wishes, cx| {
            if let Some(wishes) = wishes {
                session.note_wishes(wishes, cx);
                session.renew_newsletters(cx);
            }
        });
    }

    /// The wishes in the store were changed, here or by a new device. The worker
    /// does what is due and tells of all of them.
    pub fn renew_newsletters(&mut self, _: &mut Context<Self>) {
        self.call_for_newsletters();
    }

    /// Notes what became of the wishes, and says it of those that ended just
    /// now.
    pub(in crate::session) fn note_wishes(
        &mut self,
        wishes: Vec<Unsubscribe>,
        cx: &mut Context<Self>,
    ) {
        let known = self.area_mut::<Newsletters>().wishes.replace(wishes);
        let ended = self.wishes().iter().find(|wish| {
            let before = known.iter().flatten().find(|it| it.id == wish.id);
            let was_open = before.is_some_and(|it| it.state != UnsubscribeState::Ended);
            was_open && wish.state == UnsubscribeState::Ended
        });
        if let Some(words) = ended.map(wish_words) {
            self.inform(words, cx);
        }
        cx.notify();
    }

    fn wishes(&self) -> &[Unsubscribe] {
        let newsletters = self.area::<Newsletters>();
        let wishes = newsletters.and_then(|it| it.wishes.as_deref());
        wishes.unwrap_or_default()
    }

    /// What became of the newsletter that this mail belongs to.
    pub fn wish_about(
        &self,
        account: &AccountId,
        content: &MessageContent,
    ) -> Option<&Unsubscribe> {
        let wishes = self.wishes();
        let newsletter = (!wishes.is_empty()).then(|| Newsletter::of(account, content))??;
        let mut wishes = wishes.iter();
        wishes.find(|wish| wish.content.newsletter == newsletter)
    }

    /// Letter was closed before these went out, so nobody knows whether the
    /// user still wants it.
    pub fn asking_wishes(&self) -> Vec<Unsubscribe> {
        let asking = |wish: &&Unsubscribe| wish.state == UnsubscribeState::Asking;
        self.wishes().iter().filter(asking).cloned().collect()
    }
}

/// Reading from the disk, on a worker that may wait.
fn spawn_on<T: Send + 'static>(
    session: &Session,
    work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> impl Future<Output = anyhow::Result<T>> + Send + 'static {
    let runtime = session.services.runtime.handle().clone();
    async move { runtime.spawn_blocking(work).await? }
}

/// Whether nothing is left to do about it, neither for Letter nor for the user.
pub fn is_left(wish: &Unsubscribe) -> bool {
    let result = wish.result.as_ref();
    let is_out = matches!(
        result,
        Some(UnsubscribeResult::Requested | UnsubscribeResult::Written(_))
    );
    is_out && !wish.still_writes()
}

/// What became of a wish, in one or two short sentences.
pub fn wish_words(wish: &Unsubscribe) -> String {
    use UnsubscribeResult as Result;
    let words = match (wish.state, &wish.result) {
        (UnsubscribeState::Asking, _) => t!("newsletters.asking", who = wish.content.sender),
        (_, Some(Result::Requested)) => t!("newsletters.requested"),
        (_, Some(Result::Written(_))) => t!("newsletters.written"),
        (_, Some(Result::Page(page))) => {
            let host = page.host_str().unwrap_or_default();
            t!("newsletters.page", host = host)
        }
        (_, Some(Result::NoWay)) => t!("newsletters.no_way"),
        (_, Some(Result::NotNow { .. })) => t!("newsletters.not_now"),
        (_, Some(Result::Refused { reason })) => t!("newsletters.refused", reason = reason),
        (_, Some(Result::Unclear { .. })) => t!("newsletters.unclear"),
        (UnsubscribeState::Working, None) => t!("newsletters.working"),
        (UnsubscribeState::Held | UnsubscribeState::Ended, None) => t!("newsletters.waits"),
    };
    if wish.wrote_again_at.is_some() {
        return format!("{words} {}", t!("newsletters.still_writes"));
    }
    words.into_owned()
}
