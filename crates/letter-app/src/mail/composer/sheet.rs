use gpui::{App, Context, Div, Focusable, KeyBinding, Window, actions, div, prelude::*, px};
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

actions!(composer, [AddCopy]);

const COMPOSER: &str = "Composer";

pub fn bind_keys(cx: &mut App) {
    let keys = main_key!("shift-c");
    cx.bind_keys([KeyBinding::new(keys, AddCopy, Some(COMPOSER))]);
}

impl Composer {
    fn add_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.has_cc = true;
        window.focus(&self.cc.focus_handle(cx), cx);
        cx.notify();
    }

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
                cx.listener(|this, _, window, cx| this.add_copy(window, cx)),
            )
            .keys(shortcut("⇧C"))
            .off_the_way()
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
                    .child(labelled("compose.to", self.to.clone(), cx).flex_1())
                    .children(more),
            )
            .when(self.has_cc, |this| {
                this.child(labelled("compose.cc", self.cc.clone(), cx))
            })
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
            .key_context(COMPOSER)
            .on_action(cx.listener(|this, _: &AddCopy, window, cx| this.add_copy(window, cx)))
            .size_full()
            .p(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .type_body()
            .child(self.head(cx))
            .child(self.recipients(cx))
            .child(labelled("compose.subject", self.subject.clone(), cx))
            .child(self.body_field(cx))
            .when(has_files, |this| this.child(self.files.clone()))
            .child(self.foot(cx))
    }
}

/// The word stays when the field is filled, or a name in the wrong line would
/// look right.
fn labelled(key: &str, field: impl IntoElement, cx: &App) -> Div {
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(dp(12.))
        .child(
            div()
                .w(dp(64.))
                .flex_none()
                .text_color(Palette::of(cx).muted)
                .child(t!(key).into_owned()),
        )
        .child(div().flex_1().min_w_0().child(field))
}
