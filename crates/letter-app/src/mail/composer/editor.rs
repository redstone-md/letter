use gpui::{App, Context, Entity, Focusable, Window, div, prelude::*, px};
use letter_mail::{Address, Draft};
use rust_i18n::t;

use crate::mail::{AttachmentTray, accept_files, attach_button};
use crate::{
    session::{
        Page, Session,
        writing::{DraftKeeper, Letter, Sending, Slot},
    },
    shared::{
        dates::DateLabel,
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconName, TextField, TextFieldEvent, TypeScale, dp},
    },
};

/// Writes a new message, or goes on with a draft.
pub struct Composer {
    session: Entity<Session>,
    to: Entity<TextField>,
    subject: Entity<TextField>,
    body: Entity<TextField>,
    files: Entity<AttachmentTray>,
    keeper: Entity<DraftKeeper>,
    /// What the fields do not show: the account, the thread, a quotation.
    base: Option<Letter>,
    is_open: bool,
}

impl Composer {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let to = cx.new(|cx| TextField::new(t!("compose.to"), cx));
        let subject = cx.new(|cx| TextField::new(t!("compose.subject"), cx));
        let body = cx.new(|cx| {
            TextField::new(t!("compose.body"), cx)
                .multiline(false)
                .frameless()
        });
        for field in [&to, &subject, &body] {
            cx.subscribe(field, |this, _, event: &TextFieldEvent, cx| {
                if *event == TextFieldEvent::Changed {
                    this.keep(cx);
                }
            })
            .detach();
        }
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
            files,
            to,
            subject,
            body,
            keeper,
            base: None,
            is_open: false,
        }
    }

    pub fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.to.focus_handle(cx), cx);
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
            let is_addressed = !letter.draft.to.is_empty();
            self.show(Some(letter), cx);
            let field = if is_addressed { &self.body } else { &self.to };
            window.focus(&field.focus_handle(cx), cx);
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
        self.base = letter;
        let to: Vec<_> = draft.to.iter().map(Address::typed).collect();
        for (field, text) in [
            (&self.to, to.join(", ")),
            (&self.subject, draft.subject),
            (&self.body, draft.body),
        ] {
            field.update(cx, |field, cx| field.set_text(&text, cx));
        }
        self.files
            .update(cx, |tray, cx| tray.fill(files.unwrap_or_default(), cx));
    }

    fn letter(&self, cx: &App) -> Option<Letter> {
        let base = self.base.clone();
        let account = match &base {
            Some(letter) => letter.account.clone(),
            None => self.session.read(cx).current_account()?.id.clone(),
        };
        let draft = base.as_ref().map(|letter| letter.draft.clone());
        Some(Letter {
            account,
            answers: base.and_then(|letter| letter.answers),
            draft: Draft {
                to: Address::parse_list(self.to.read(cx).text()),
                subject: self.subject.read(cx).text().trim().to_owned(),
                body: self.body.read(cx).text().to_owned(),
                ..draft.unwrap_or_default()
            },
            files: self.files.read(cx).files(),
            follow_up: None,
        })
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        if let Some(letter) = self.letter(cx).filter(|_| self.is_open) {
            self.keeper
                .update(cx, |keeper, cx| keeper.touch(letter, cx));
        }
        cx.notify();
    }

    fn is_ready(&self, cx: &App) -> bool {
        self.session.read(cx).writing.sending.is_none()
            && self.letter(cx).is_some_and(|letter| {
                let draft = &letter.draft;
                let has_text = !draft.body.trim().is_empty() || draft.original.is_some();
                draft.recipients().next().is_some() && (has_text || !letter.files.is_empty())
            })
    }

    fn send(&mut self, cx: &mut Context<Self>) {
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
}

impl Render for Composer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let has_files = !self.files.read(cx).is_empty();
        let is_ready = self.is_ready(cx);
        let session = self.session.read(cx);
        let sender = match &self.base {
            Some(letter) => session.account(&letter.account),
            None => session.current_account(),
        };
        let sender = sender.map(|account| account.address.clone());
        let sender = sender.unwrap_or_default();
        let saved_at = self.keeper.read(cx).saved_at.map(|at| {
            let time = DateLabel::new(at).time();
            t!("drafts.saved_at", time = time).into_owned()
        });
        accept_files(div(), &self.files, cx)
            .size_full()
            .p(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .type_body()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(
                        div()
                            .flex_1()
                            .type_title()
                            .child(t!("compose.title").into_owned()),
                    )
                    .child(
                        div()
                            .type_body()
                            .text_color(palette.muted)
                            .child(t!("compose.from", address = sender).into_owned()),
                    ),
            )
            .child(self.to.clone())
            .child(self.subject.clone())
            .child(
                div()
                    .id("compose-body")
                    .flex_1()
                    .min_h_0()
                    .p(dp(12.))
                    .overflow_y_scroll()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(palette.bar)
                    .on_click(cx.listener(|this, _, window, cx| {
                        window.focus(&this.body.focus_handle(cx), cx);
                    }))
                    .child(self.body.clone()),
            )
            .when(has_files, |this| this.child(self.files.clone()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(attach_button(&self.files))
                    .child(
                        div()
                            .flex_1()
                            .type_note()
                            .text_color(palette.muted)
                            .children(saved_at),
                    )
                    .child(
                        Button::new("send", t!("action.send"))
                            .icon(IconName::Send)
                            .key(shortcut("↵"))
                            .primary()
                            .disabled(!is_ready)
                            .on_click(cx.listener(|this, _, _, cx| this.send(cx))),
                    )
                    .child(Button::new("leave-compose", t!("compose.leave")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.session.update(cx, Session::show_home);
                        }),
                    )),
            )
    }
}
