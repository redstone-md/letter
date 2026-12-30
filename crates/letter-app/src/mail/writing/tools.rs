//! What every editor of a letter holds beside its text, and the steps that are
//! the same wherever somebody writes.

use std::rc::Rc;

use gpui::{App, Context, Entity, prelude::*};
use letter_mail::{Address, Draft, SendPlan};

use super::{AfterLine, OriginalAct, Remedy, Review, SenderChosen, SenderPicker};
use crate::{
    mail::{
        AttachmentTray,
        questions::{Question, Timing, WhenChosen},
    },
    session::{
        Session,
        writing::{
            DraftKeeper, FollowUp, Letter, LetterFile, Sending, Slot, checks::asks_somebody,
        },
    },
    shared::ui::TextField,
};

pub struct Tools {
    pub session: Entity<Session>,
    pub files: Entity<AttachmentTray>,
    pub keeper: Entity<DraftKeeper>,
    pub sender: Entity<SenderPicker>,
    pub after: Entity<AfterLine>,
    pub review: Entity<Review>,
    pub shows_original: bool,
    /// "Send later". `None` when it goes out at once.
    pub plan: Option<SendPlan>,
    /// Counts the letters that were shown, so that the news of one does not
    /// reach the next.
    pub turn: u64,
}

impl Tools {
    /// `is_answer` for the field below a mail, where the address stands folded.
    pub fn new<T: Editor>(session: &Entity<Session>, is_answer: bool, cx: &mut Context<T>) -> Self {
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |this, _, cx| this.keep(cx)).detach();
        let keeper = cx.new(|cx| DraftKeeper::new(session.clone(), cx));
        cx.observe(&keeper, |_, _, cx| cx.notify()).detach();
        let sender = cx.new(|cx| SenderPicker::new(session.clone(), is_answer, cx));
        cx.subscribe(&sender, |this, _, _: &SenderChosen, cx| this.keep(cx))
            .detach();
        let review = cx.new(|_| Review::new(session.clone()));
        cx.observe(&review, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&review, |this, _, remedy: &Remedy, cx| {
            this.put_right(remedy, cx)
        })
        .detach();
        Self {
            files,
            keeper,
            sender,
            after: cx.new(|_| AfterLine::new(session.clone())),
            review,
            session: session.clone(),
            shows_original: false,
            plan: None,
            turn: 0,
        }
    }

    /// When the letter goes out.
    pub fn plan_for(&mut self, plan: Option<SendPlan>, cx: &mut App) {
        self.plan = plan;
        let at = plan.map(|plan| plan.at);
        self.after.update(cx, |after, cx| after.leave_at(at, cx));
    }

    /// Looks at the letter as it is now, unless nothing `is_written` yet, and
    /// saves it soon.
    pub fn stand_by<T>(&self, letter: Letter, is_written: bool, cx: &mut Context<T>) {
        let asks = asks_somebody(&letter);
        self.after.update(cx, |after, cx| after.set_asks(asks, cx));
        if is_written {
            let sender = self.sender.read(cx).address(cx);
            let looked_at = letter.clone();
            self.review
                .update(cx, |review, cx| review.look(looked_at, sender, cx));
        }
        self.keeper
            .update(cx, |keeper, cx| keeper.touch(letter, cx));
    }
}

/// An editor of letters. The provided steps are the ones of all of them.
pub trait Editor: Sized + 'static {
    fn tools(&self) -> &Tools;
    fn tools_mut(&mut self) -> &mut Tools;

    /// What the fields do not show.
    fn base_mut(&mut self) -> Option<&mut Letter>;

    /// Where the text of the letter is written.
    fn text_field(&self) -> &Entity<TextField>;

    fn subject_field(&self) -> Option<&Entity<TextField>> {
        None
    }

    fn recipients(&self, cx: &App) -> Vec<Address>;

    /// Looks at what the fields hold now, and saves it soon.
    fn keep(&mut self, cx: &mut Context<Self>);

    /// Changes whom the letter goes to.
    fn change_people(&mut self, change: impl FnOnce(&mut Letter), cx: &mut Context<Self>);

    /// Sends the letter on the screen, if there is one.
    fn send(&mut self, cx: &mut Context<Self>);

    /// Asks when the letter goes out, and sends it then.
    fn ask_time(&mut self, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let send = move |plan, cx: &mut App| {
            this.update(cx, |this, cx| {
                this.tools_mut().plan_for(Some(plan), cx);
                this.send(cx);
                cx.notify();
            })
            .ok();
        };
        let timing = Timing {
            subject: None,
            at: self.tools().plan.map(|plan| plan.at),
            then: WhenChosen::Send(Rc::new(send)),
        };
        let session = self.tools().session.clone();
        session.update(cx, |session, cx| {
            session.put_question(Question::SendTime(timing), cx);
        });
    }

    /// The letter on the screen is out of this editor for good.
    fn begin_after(&mut self, cx: &mut Context<Self>);

    fn put_right(&mut self, remedy: &Remedy, cx: &mut Context<Self>) {
        match remedy {
            Remedy::Attach => self.tools().files.update(cx, AttachmentTray::choose),
            Remedy::WriteAs(address) => {
                let address = address.clone();
                self.tools()
                    .sender
                    .update(cx, |sender, cx| sender.choose(address, cx));
            }
            Remedy::HideRecipients => self.change_people(Letter::hide_recipients, cx),
            Remedy::Replace { address, by } => {
                self.change_people(|letter| replace(&mut letter.draft, address, by), cx);
            }
        }
        self.keep(cx);
    }

    fn change_original(&mut self, act: OriginalAct, cx: &mut Context<Self>) {
        if act == OriginalAct::Fold {
            let tools = self.tools_mut();
            tools.shows_original = !tools.shows_original;
            return cx.notify();
        }
        let base = self.base_mut();
        if base.is_some_and(|base| act.change(&mut base.draft.original)) {
            let mut files = self.tools().files.read(cx).files();
            files.retain(LetterFile::is_attached);
            self.tools()
                .files
                .update(cx, |tray, cx| tray.fill(files, cx));
            self.keep(cx);
        }
    }

    /// The letter left this editor for good, or it stays here.
    fn hand_over(
        &mut self,
        is_gone: bool,
        turn: u64,
        (letter, slot): (Letter, Slot),
        cx: &mut Context<Self>,
    ) {
        let is_shown = self.tools().turn == turn;
        if is_gone && is_shown {
            self.begin_after(cx);
        } else if !is_gone {
            self.tools().keeper.update(cx, |keeper, cx| {
                if is_shown {
                    keeper.go_on(letter, slot);
                } else {
                    keeper.keep_apart(letter, slot, cx);
                }
            });
        }
    }

    /// Sends it, unless the review has something to say first.
    fn post(&mut self, mut letter: Letter, cx: &mut Context<Self>) {
        let tools = self.tools();
        let sender = tools.sender.read(cx).address(cx);
        let may_go =
            |review: &mut Review, cx: &mut Context<Review>| review.lets_go(&letter, &sender, cx);
        if !tools.review.update(cx, may_go) {
            return cx.notify();
        }
        letter.follow_up = tools
            .after
            .read(cx)
            .wish(cx)
            .as_ref()
            .map(FollowUp::written);
        letter.plan = tools.plan;
        let slot = self.take_slot(cx);
        let (kept, this) = ((letter.clone(), slot.clone()), cx.entity().downgrade());
        let turn = self.tools().turn;
        let session = self.tools().session.clone();
        session.update(cx, |session, cx| {
            let what = Sending::of(letter.answers.as_ref(), session);
            session.post(letter, slot, what, cx, move |is_posted, cx| {
                this.update(cx, |this, cx| this.hand_over(is_posted, turn, kept, cx))
                    .ok();
            });
        });
    }

    /// The place of the letter among the drafts. The keeper lets go of it.
    fn take_slot(&self, cx: &mut Context<Self>) -> Slot {
        let known = self.tools().keeper.update(cx, |keeper, _| keeper.take());
        known.map_or_else(Slot::default, |(_, slot)| slot)
    }
}

fn replace(draft: &mut Draft, address: &str, by: &str) {
    let everybody = draft.to.iter_mut().chain(&mut draft.cc);
    for person in everybody.chain(&mut draft.bcc) {
        if person.is(address) {
            *person = Address::new("", by);
        }
    }
}
