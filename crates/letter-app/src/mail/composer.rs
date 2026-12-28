use gpui::{Context, Entity, Focusable, Window, div, prelude::*, px};
use letter_mail::{Address, Draft};
use rust_i18n::t;

use super::{AttachmentTray, accept_files, attach_button};
use crate::{
    session::Session,
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconName, TextField, TextFieldEvent, TypeScale, dp},
    },
};

/// Writes a new message.
pub struct Composer {
    session: Entity<Session>,
    to: Entity<TextField>,
    subject: Entity<TextField>,
    body: Entity<TextField>,
    files: Entity<AttachmentTray>,
}

impl Composer {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let to = cx.new(|cx| TextField::new(t!("compose.to"), cx));
        let subject = cx.new(|cx| TextField::new(t!("compose.subject"), cx));
        let body = cx.new(|cx| {
            TextField::new(t!("compose.body"), cx)
                .multiline(false)
                .frameless()
        });
        for field in [&to, &subject, &body] {
            cx.observe(field, |_, _, cx| cx.notify()).detach();
        }
        cx.subscribe(&body, |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted && this.is_ready(cx) {
                this.send(cx);
            }
        })
        .detach();
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            files,
            to,
            subject,
            body,
        }
    }

    pub fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.to.focus_handle(cx), cx);
    }

    fn draft(&self, cx: &Context<Self>) -> Draft {
        Draft {
            to: Address::parse_list(self.to.read(cx).text()),
            subject: self.subject.read(cx).text().trim().to_owned(),
            body: self.body.read(cx).text().to_owned(),
            ..Draft::default()
        }
    }

    fn is_ready(&self, cx: &Context<Self>) -> bool {
        let draft = self.draft(cx);
        !draft.to.is_empty()
            && (!self.files.read(cx).is_empty() || !draft.body.trim().is_empty())
            && self.session.read(cx).sending.is_none()
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        let fields = [self.to.clone(), self.subject.clone(), self.body.clone()];
        let files = self.files.clone();
        let paths = files.read(cx).paths();
        self.session.update(cx, |session, cx| {
            session.send_new(draft, paths, cx, move |cx| {
                files.update(cx, AttachmentTray::clear);
                for field in fields {
                    field.update(cx, |field, cx| field.set_text("", cx));
                }
            });
        });
    }
}

impl Render for Composer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let has_files = !self.files.read(cx).is_empty();
        let is_ready = self.is_ready(cx);
        let sender = self
            .session
            .read(cx)
            .current_account()
            .map(|account| account.address.clone())
            .unwrap_or_default();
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
                    .child(div().flex_1())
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
