//! Which letter is in the fields, and where it goes when the page is left.

use gpui::{App, Context, Entity, Focusable, Window, prelude::*};
use letter_mail::{Address, Draft};
use rust_i18n::t;

use crate::{
    mail::{AttachmentTray, recipients::RecipientField},
    session::{
        Page, Session,
        writing::{DraftKeeper, Letter, Sending, Slot},
    },
    shared::ui::{TextField, TextFieldEvent},
};

/// Writes a new message, or goes on with a draft.
pub struct Composer {
    pub(super) session: Entity<Session>,
    /// The own address the user chose; `None` follows the recipient.
    pub(super) from: Option<String>,
    pub(super) is_choosing_sender: bool,
    pub(super) to: Entity<RecipientField>,
    pub(super) cc: Entity<RecipientField>,
    pub(super) has_cc: bool,
    pub(super) subject: Entity<TextField>,
    pub(super) body: Entity<TextField>,
    pub(super) files: Entity<AttachmentTray>,
    pub(super) keeper: Entity<DraftKeeper>,
    /// What the fields do not show: the account, the thread, a quotation.
    base: Option<Letter>,
    is_open: bool,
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
        let subject = cx.new(|cx| TextField::new(t!("compose.subject"), cx));
        let body = cx.new(|cx| {
            TextField::new(t!("compose.body"), cx)
                .multiline(false)
                .frameless()
        });
        for field in [&subject, &body] {
            cx.subscribe(field, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Changed {
                    this.keep(cx);
                }
            })
            .detach();
        }
        // The buttons for lists follow the cursor.
        cx.observe(&body, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&body, |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted {
                this.send(cx);
            }
        })
        .detach();
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |this, _, cx| this.keep(cx)).detach();
        let keeper = cx.new(|cx| DraftKeeper::new(session.clone(), cx));
        cx.observe(&keeper, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            from: None,
            is_choosing_sender: false,
            files,
            to,
            cc,
            has_cc: false,
            subject,
            body,
            keeper,
            base: None,
            is_open: false,
        }
    }

    pub fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        let is_begun = !self.to.read(cx).text(cx).is_empty();
        let field = if is_begun {
            self.body.focus_handle(cx)
        } else {
            self.to.focus_handle(cx)
        };
        window.focus(&field, cx);
    }

    /// Closing the sheet keeps the letter among the drafts, and the next one is
    /// another letter.
    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_open = session.read(cx).page == Page::Compose;
        let was_open = std::mem::replace(&mut self.is_open, is_open);
        let wants_other = session.read(cx).writing.to_open.is_some();
        if was_open && (!is_open || wants_other) {
            self.leave(cx);
        }
        if let Some(draft) = session.update(cx, |session, _| session.writing.to_open.take()) {
            let id = draft.id;
            session.update(cx, |session, _| {
                session.writing.in_composer = Some(id);
            });
            let letter = Letter::from_stored(draft);
            let slot = Slot::of(id, letter.files.clone());
            self.keeper
                .update(cx, |keeper, _| keeper.go_on(letter.clone(), slot));
            self.show(Some(letter), cx);
            self.focus_first(window, cx);
        }
        cx.notify();
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        let is_kept = self.keeper.update(cx, |keeper, cx| keeper.leave(cx));
        self.session.update(cx, |session, cx| {
            session.writing.in_composer = None;
            if is_kept {
                session.inform(t!("drafts.kept"), cx);
            }
        });
        self.show(None, cx);
    }

    fn show(&mut self, letter: Option<Letter>, cx: &mut Context<Self>) {
        let draft = letter.as_ref().map(|letter| letter.draft.clone());
        let draft = draft.unwrap_or_default();
        let files = letter.as_ref().map(|letter| letter.files.clone());
        self.from = letter
            .as_ref()
            .and_then(|letter| self.sender_of(letter, cx));
        self.is_choosing_sender = false;
        self.has_cc = !draft.cc.is_empty();
        self.base = letter;
        for (field, people) in [(&self.to, draft.to), (&self.cc, draft.cc)] {
            let typed: Vec<_> = people.iter().map(Address::typed).collect();
            let text = typed.join(", ");
            field.update(cx, |field, cx| field.set_text(&text, cx));
        }
        for (field, text) in [(&self.subject, draft.subject), (&self.body, draft.body)] {
            field.update(cx, |field, cx| field.set_text(&text, cx));
        }
        self.files
            .update(cx, |tray, cx| tray.fill(files.unwrap_or_default(), cx));
    }

    /// The address that a stored letter leaves from.
    fn sender_of(&self, letter: &Letter, cx: &App) -> Option<String> {
        let chosen = letter.draft.from.as_ref().map(|from| from.email.clone());
        let session = self.session.read(cx);
        let main = || Some(session.account(&letter.account)?.address.clone());
        chosen.or_else(main)
    }

    pub(super) fn letter(&self, cx: &App) -> Option<Letter> {
        let base = self.base.clone();
        let session = self.session.read(cx);
        let sender = self.sender(cx);
        let account = session.account(&session.account_with(&sender)?)?;
        let is_main = account.address.eq_ignore_ascii_case(&sender);
        let own = account.identity_of(&sender).filter(|_| !is_main);
        let draft = base.as_ref().map(|letter| letter.draft.clone());
        Some(Letter {
            account: account.id.clone(),
            answers: base.and_then(|letter| letter.answers),
            draft: Draft {
                from: own.map(|own| Address::new(&own.name, &own.email)),
                to: Address::parse_list(self.to.read(cx).text(cx)),
                cc: Address::parse_list(self.cc.read(cx).text(cx)),
                subject: self.subject.read(cx).text().trim().to_owned(),
                body: self.body.read(cx).text().to_owned(),
                ..draft.unwrap_or_default()
            },
            files: self.files.read(cx).files(),
            follow_up: None,
        })
    }

    pub(super) fn keep(&mut self, cx: &mut Context<Self>) {
        if let Some(letter) = self.letter(cx).filter(|_| self.is_open) {
            self.keeper
                .update(cx, |keeper, cx| keeper.touch(letter, cx));
        }
        cx.notify();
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
        let Some(letter) = self.letter(cx).filter(|_| self.is_ready(cx)) else {
            return;
        };
        let known = self.keeper.update(cx, |keeper, _| keeper.take());
        let slot = known.map_or_else(Slot::default, |(_, slot)| slot);
        let (kept, this) = ((letter.clone(), slot.clone()), cx.entity().downgrade());
        self.session.update(cx, |session, cx| {
            session.post(
                letter,
                slot,
                Sending::NewMail,
                cx,
                move |is_posted, session, cx| {
                    this.update(cx, |this, cx| {
                        if is_posted {
                            this.is_open = false;
                            this.show(None, cx);
                        } else {
                            let (letter, slot) = kept;
                            this.keeper
                                .update(cx, |keeper, _| keeper.go_on(letter, slot));
                        }
                    })
                    .ok();
                    if is_posted {
                        session.writing.in_composer = None;
                        session.close_composer(cx);
                    }
                },
            );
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
