use gpui::{Context, Div, Focusable, Window, div, prelude::*, px};
use rust_i18n::t;

use super::Composer;
use crate::{
    attention::TextLink,
    mail::{accept_files, attach_button},
    session::Session,
    shared::{
        dates::DateLabel,
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconButton, IconName, TypeScale, dp, line_tools},
    },
};

impl Composer {
    fn head(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(
                div()
                    .flex_1()
                    .whitespace_nowrap()
                    .type_title()
                    .child(t!("compose.title").into_owned()),
            )
            .child(self.sender_choice(cx))
    }

    fn recipients(&self, cx: &Context<Self>) -> Div {
        let more = (!self.has_cc).then(|| {
            TextLink::new(
                "add-copy",
                t!("compose.cc"),
                cx.listener(|this, _, window, cx| {
                    this.has_cc = true;
                    window.focus(&this.cc.focus_handle(cx), cx);
                    cx.notify();
                }),
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(12.))
                    .child(div().flex_1().min_w_0().child(self.to.clone()))
                    .children(more),
            )
            .when(self.has_cc, |this| this.child(self.cc.clone()))
    }

    fn body_field(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("compose-body")
            .flex_1()
            .min_h_0()
            .p(dp(12.))
            .overflow_y_scroll()
            .rounded(px(7.))
            .border_1()
            .border_color(Palette::of(cx).bar)
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.body.focus_handle(cx), cx);
            }))
            .child(self.body.clone())
    }

    fn foot(&self, cx: &Context<Self>) -> Div {
        let is_blank = self.letter(cx).is_none_or(|letter| letter.is_blank());
        let saved_at = self.keeper.read(cx).saved_at;
        let note = saved_at.map_or_else(
            || t!("compose.keeps"),
            |at| t!("drafts.saved_at", time = DateLabel::new(at).time()),
        );
        let send = Button::new("send", t!("action.send"))
            .icon(IconName::Send)
            .key(shortcut("↵"))
            .primary()
            .disabled(!self.is_ready(cx))
            .on_click(cx.listener(|this, _, _, cx| this.send(cx)));
        // Leaving keeps the draft in every case; the words say so before.
        let leave = Button::new("leave-compose", t!("compose.leave")).on_click(cx.listener(
            |this, _, _, cx| {
                this.session.update(cx, Session::show_home);
            },
        ));
        let delete = IconButton::new("delete-draft", IconName::Trash, t!("drafts.discard"))
            .on_click(cx.listener(|this, _, _, cx| this.discard(cx)));
        div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(attach_button(&self.files))
            .child(line_tools(&self.body, cx))
            .when(!is_blank, |this| this.child(delete))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .type_note()
                    .text_color(Palette::of(cx).muted)
                    .child(note.into_owned()),
            )
            .child(leave)
            .child(send)
    }
}

impl Render for Composer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_files = !self.files.read(cx).is_empty();
        accept_files(div(), &self.files, cx)
            .size_full()
            .p(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .type_body()
            .child(self.head(cx))
            .child(self.recipients(cx))
            .child(self.subject.clone())
            .child(self.body_field(cx))
            .when(has_files, |this| this.child(self.files.clone()))
            .child(self.foot(cx))
    }
}
