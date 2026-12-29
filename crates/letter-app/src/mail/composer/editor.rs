//! The letter in the fields: what it holds, how it is kept and sent.

use gpui::{App, Context, Entity, FocusHandle, Focusable, Window, prelude::*};
use letter_mail::{Address, Draft};
use rust_i18n::t;

use crate::{
    mail::{
        AttachmentTray,
        recipients::RecipientField,
        writing::{AfterLine, Remedy, Review, SenderChosen, SenderPicker},
    },
    session::{
        Session,
        writing::{DraftKeeper, FollowUp, Letter, Sending, Slot, checks::asks_somebody},
    },
    shared::ui::{TextField, TextFieldEvent},
};

/// Writes a new message, or goes on with a draft.
pub struct Composer {
    pub(super) session: Entity<Session>,
    pub(super) sender: Entity<SenderPicker>,
    pub(super) to: Entity<RecipientField>,
    pub(super) cc: Entity<RecipientField>,
    pub(super) bcc: Entity<RecipientField>,
    pub(super) has_copies: bool,
    pub(super) subject: Entity<TextField>,
    pub(super) body: Entity<TextField>,
    pub(super) signature: Entity<TextField>,
    /// The signature of the address as it was put in. Another text is the
    /// user's own and stays when the address changes.
    pub(super) usual_signature: String,
    pub(super) files: Entity<AttachmentTray>,
    pub(super) after: Entity<AfterLine>,
    pub(super) review: Entity<Review>,
    pub(super) keeper: Entity<DraftKeeper>,
    /// What the fields do not show: the account, the thread, a quotation.
    pub(super) base: Option<Letter>,
    pub(super) shows_original: bool,
    pub(super) is_open: bool,
    /// Counts the letters that were shown, so that the news of one does not
    /// reach the next.
    pub(super) turn: u64,
}

impl Composer {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let recipients = |label: &str, cx: &mut Context<Self>| {
            let field =
                cx.new(|cx| RecipientField::new(session.clone(), t!(label).into_owned(), cx));
            cx.subscribe(&field, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Changed {
                    this.keep(cx);
                }
            })
            .detach();
            field
        };
        let to = recipients("compose.to", cx);
        let cc = recipients("compose.cc", cx);
        let bcc = recipients("compose.bcc", cx);
        let subject = cx.new(|cx| TextField::new(t!("compose.subject"), cx).labelled());
        let body = cx.new(|cx| {
            let field = TextField::new(t!("compose.body"), cx).multiline(false);
            field.formatted().frameless()
        });
        let signature = cx.new(|cx| {
            let field = TextField::new(t!("compose.signature"), cx).multiline(false);
            field.frameless()
        });
        for field in [&subject, &body, &signature] {
            cx.subscribe(field, |this, _, event: &TextFieldEvent, cx| match event {
                TextFieldEvent::Changed => this.keep(cx),
                TextFieldEvent::Submitted => {}
            })
            .detach();
        }
        // The buttons for lists follow the cursor.
        cx.observe(&body, |_, _, cx| cx.notify()).detach();
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |this, _, cx| this.keep(cx)).detach();
        let keeper = cx.new(|cx| DraftKeeper::new(session.clone(), cx));
        cx.observe(&keeper, |_, _, cx| cx.notify()).detach();
        let sender = cx.new(|cx| SenderPicker::new(session.clone(), false, cx));
        cx.subscribe(&sender, |this, _, _: &SenderChosen, cx| this.keep(cx))
            .detach();
        let review = cx.new(|_| Review::new(session.clone()));
        cx.observe(&review, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&review, |this, _, remedy: &Remedy, cx| {
            this.put_right(remedy, cx)
        })
        .detach();
        Self {
            after: cx.new(|_| AfterLine::new(session.clone())),
            session,
            sender,
            to,
            cc,
            bcc,
            has_copies: false,
            subject,
            body,
            signature,
            usual_signature: String::new(),
            files,
            review,
            keeper,
            base: None,
            shows_original: false,
            is_open: false,
            turn: 0,
        }
    }

    /// The letter as the fields hold it now.
    pub(super) fn letter(&self, cx: &App) -> Option<Letter> {
        let base = self.base.clone();
        let session = self.session.read(cx);
        let sender = self.sender.read(cx).address(cx);
        let account = session.account(&session.account_with(&sender)?)?;
        let draft = base.as_ref().map(|letter| letter.draft.clone());
        let signature = self.signature.read(cx).text();
        Some(Letter {
            account: account.id.clone(),
            answers: base.and_then(|letter| letter.answers),
            draft: Draft {
                from: session.identity(account, &sender),
                to: self.to.read(cx).people(cx),
                cc: self.cc.read(cx).people(cx),
                bcc: self.bcc.read(cx).people(cx),
                subject: self.subject.read(cx).text().trim().to_owned(),
                body: self.body.read(cx).text().to_owned(),
                signature: (signature != self.usual_signature)
                    .then(|| signature.trim_end().to_owned()),
                ..draft.unwrap_or_default()
            },
            files: self.files.read(cx).files(),
            follow_up: None,
        })
    }

    pub(super) fn keep(&mut self, cx: &mut Context<Self>) {
        self.follow_sender(cx);
        if let Some(letter) = self.letter(cx).filter(|_| self.is_open) {
            let asks = asks_somebody(&letter);
            self.after.update(cx, |after, cx| after.set_asks(asks, cx));
            let sender = self.sender.read(cx).address(cx);
            let looked_at = letter.clone();
            self.review
                .update(cx, |review, cx| review.look(looked_at, sender, cx));
            self.keeper
                .update(cx, |keeper, cx| keeper.touch(letter, cx));
        }
        cx.notify();
    }

    fn put_right(&mut self, remedy: &Remedy, cx: &mut Context<Self>) {
        match remedy {
            Remedy::Attach => self.files.update(cx, AttachmentTray::choose),
            Remedy::WriteAs(address) => {
                let address = address.clone();
                self.sender
                    .update(cx, |sender, cx| sender.choose(address, cx));
            }
            Remedy::HideRecipients => {
                if let Some(mut letter) = self.letter(cx) {
                    letter.hide_recipients();
                    self.show_people(letter.draft, cx);
                }
            }
            Remedy::Replace { address, by } => {
                if let Some(Letter { mut draft, .. }) = self.letter(cx) {
                    let everybody = draft.to.iter_mut().chain(&mut draft.cc);
                    for person in everybody.chain(&mut draft.bcc) {
                        if person.is(address) {
                            *person = Address::new("", by);
                        }
                    }
                    self.show_people(draft, cx);
                }
            }
        }
        self.keep(cx);
    }

    pub(super) fn is_ready(&self, cx: &App) -> bool {
        self.session.read(cx).writing.sending.is_none()
            && self.letter(cx).is_some_and(|letter| {
                let draft = &letter.draft;
                let has_text = !draft.body.trim().is_empty() || draft.original.is_some();
                draft.recipients().next().is_some() && (has_text || !letter.files.is_empty())
            })
    }

    pub(super) fn send(&mut self, cx: &mut Context<Self>) {
        let Some(mut letter) = self.letter(cx).filter(|_| self.is_ready(cx)) else {
            return;
        };
        let sender = self.sender.read(cx).address(cx);
        let may_go =
            |review: &mut Review, cx: &mut Context<Review>| review.lets_go(&letter, &sender, cx);
        if !self.review.update(cx, may_go) {
            return cx.notify();
        }
        letter.follow_up = self.after.read(cx).wish(cx).as_ref().map(FollowUp::written);
        let known = self.keeper.update(cx, |keeper, _| keeper.take());
        let slot = known.map_or_else(Slot::default, |(_, slot)| slot);
        let (kept, this) = ((letter.clone(), slot.clone()), cx.entity().downgrade());
        let owner = self.session.clone();
        let answers = letter.answers.clone();
        let turn = self.turn;
        self.session.update(cx, |session, cx| {
            let what = Sending::of(answers.as_ref(), session);
            session.post(letter, slot, what, cx, move |is_posted, cx| {
                let is_shown = this.update(cx, |this, cx| {
                    let is_shown = this.turn == turn;
                    if is_posted && is_shown {
                        this.is_open = false;
                        // Of what was typed after "Send" nothing is a letter.
                        this.keeper.update(cx, |keeper, _| drop(keeper.take()));
                        this.show(None, cx);
                    } else if !is_posted {
                        let (letter, slot) = kept;
                        this.keeper.update(cx, |keeper, cx| {
                            if is_shown {
                                keeper.go_on(letter, slot);
                            } else {
                                keeper.keep_apart(letter, slot, cx);
                            }
                        });
                    }
                    is_shown
                });
                if is_posted && is_shown.unwrap_or_default() {
                    owner.update(cx, |session, cx| {
                        session.writing.in_composer = None;
                        session.close_composer(cx);
                    });
                }
            });
        });
    }

    /// Throws the letter away, which the user can take back.
    pub(super) fn discard(&mut self, cx: &mut Context<Self>) {
        // It is what the fields hold now, with its place among the drafts.
        self.keep(cx);
        let known = self.keeper.update(cx, |keeper, _| keeper.take());
        self.is_open = false;
        self.show(None, cx);
        self.session.update(cx, |session, cx| {
            session.writing.in_composer = None;
            session.close_composer(cx);
            if let Some((letter, slot)) = known {
                session.discard_letter(slot, letter, cx);
            }
        });
    }
}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.to.read(cx).people(cx).is_empty() {
            self.to.focus_handle(cx)
        } else {
            self.body.focus_handle(cx)
        }
    }
}
