//! The letter in the fields: what it holds, how it is kept and sent.

use gpui::{App, Context, Entity, FocusHandle, Focusable, Window, prelude::*};
use letter_mail::{Address, Draft};

use crate::{
    mail::{
        recipients::RecipientField,
        writing::{Editor, Signature, Tools},
    },
    session::{Session, writing::Letter},
    shared::ui::{TextField, TextFieldEvent},
};

/// Writes a new message, or goes on with a draft.
pub struct Composer {
    pub(super) session: Entity<Session>,
    pub(super) tools: Tools,
    pub(super) to: Entity<RecipientField>,
    pub(super) cc: Entity<RecipientField>,
    pub(super) bcc: Entity<RecipientField>,
    pub(super) has_copies: bool,
    pub(super) subject: Entity<TextField>,
    pub(super) body: Entity<TextField>,
    pub(super) signature: Signature,
    /// What the fields do not show: the account, the thread, a quotation.
    pub(super) base: Option<Letter>,
    pub(super) is_open: bool,
}

impl Composer {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let recipients = |label: &'static str, cx: &mut Context<Self>| {
            let field = cx.new(|cx| RecipientField::new(session.clone(), label, cx));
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
        let subject = cx.new(|cx| TextField::new("compose.subject", cx).labelled());
        let body = cx.new(|cx| {
            let field = TextField::new("compose.body", cx).multiline(false);
            field.formatted().frameless()
        });
        let signature = Signature::new(cx, |this: &mut Self, cx| this.keep(cx));
        for field in [&subject, &body] {
            cx.subscribe(field, |this, _, event: &TextFieldEvent, cx| match event {
                TextFieldEvent::Changed => this.keep(cx),
                TextFieldEvent::Submitted => {}
            })
            .detach();
        }
        // The buttons for lists follow the cursor.
        cx.observe(&body, |_, _, cx| cx.notify()).detach();
        Self {
            tools: Tools::new(&session, false, cx),
            session,
            to,
            cc,
            bcc,
            has_copies: false,
            subject,
            body,
            signature,
            base: None,
            is_open: false,
        }
    }

    /// The letter as the fields hold it now.
    pub(super) fn letter(&self, cx: &App) -> Option<Letter> {
        let base = self.base.clone();
        let session = self.session.read(cx);
        let sender = self.tools.sender.read(cx).address(cx);
        let account = session.account(&session.account_with(&sender)?)?;
        let draft = base.as_ref().map(|letter| letter.draft.clone());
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
                signature: self.signature.own(cx),
                ..draft.unwrap_or_default()
            },
            files: self.tools.files.read(cx).files(),
            follow_up: None,
            plan: None,
        })
    }

    pub(super) fn is_ready(&self, cx: &App) -> bool {
        self.session.read(cx).writing.sending.is_none()
            && self.letter(cx).is_some_and(|letter| {
                let draft = &letter.draft;
                let has_text = !draft.body.trim().is_empty() || draft.original.is_some();
                draft.recipients().next().is_some() && (has_text || !letter.files.is_empty())
            })
    }

    /// Throws the letter away, which the user can take back.
    pub(super) fn discard(&mut self, cx: &mut Context<Self>) {
        // It is what the fields hold now, with its place among the drafts.
        self.keep(cx);
        let known = self.tools.keeper.update(cx, |keeper, _| keeper.take());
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

impl Editor for Composer {
    fn tools(&self) -> &Tools {
        &self.tools
    }

    fn tools_mut(&mut self) -> &mut Tools {
        &mut self.tools
    }

    fn base_mut(&mut self) -> Option<&mut Letter> {
        self.base.as_mut()
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        self.follow_sender(cx);
        if let Some(letter) = self.letter(cx).filter(|_| self.is_open) {
            self.tools.stand_by(letter, true, cx);
        }
        cx.notify();
    }

    fn text_field(&self) -> &Entity<TextField> {
        &self.body
    }

    fn subject_field(&self) -> Option<&Entity<TextField>> {
        Some(&self.subject)
    }

    fn recipients(&self, cx: &App) -> Vec<Address> {
        self.to.read(cx).people(cx)
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let Some(letter) = self.letter(cx).filter(|_| self.is_ready(cx)) else {
            return;
        };
        self.post(letter, cx);
    }

    fn change_people(&mut self, change: impl FnOnce(&mut Letter), cx: &mut Context<Self>) {
        if let Some(mut letter) = self.letter(cx) {
            change(&mut letter);
            self.show_people(letter.draft, cx);
        }
    }

    /// Of what was typed after "Send" nothing is a letter.
    fn begin_after(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        self.tools
            .keeper
            .update(cx, |keeper, _| drop(keeper.take()));
        self.show(None, cx);
        self.session.update(cx, |session, cx| {
            session.writing.in_composer = None;
            session.close_composer(cx);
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
