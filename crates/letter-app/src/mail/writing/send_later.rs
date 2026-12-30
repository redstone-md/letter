//! What stands beside "Send" for a letter that goes out later.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::Editor;
use crate::{
    session::writing::plan_words,
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconButton, IconName, TypeScale, dp, icon},
    },
};

/// Asks when the letter goes out.
pub fn later_button<T: Editor>(is_ready: bool, cx: &Context<T>) -> IconButton {
    let button = IconButton::new("send-later", IconName::Clock, t!("compose.send_later"))
        .key(shortcut("Shift+↵"))
        .disabled(!is_ready);
    button.on_click(cx.listener(|this, _, _, cx| this.ask_time(cx)))
}

/// The time that was chosen for the letter, and the way back to "at once".
pub fn plan_line<T: Editor>(editor: &T, cx: &Context<T>) -> Option<Div> {
    let plan = editor.tools().plan?;
    let palette = Palette::of(cx);
    let words = t!("compose.goes_out", time = plan_words(plan));
    Some(
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(dp(8.))
            .type_body()
            .child(icon(IconName::Clock, dp(16.), palette.muted))
            .child(div().child(words.into_owned()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .type_note()
                    .text_color(palette.muted)
                    .child(t!("outbox.when_running").into_owned()),
            )
            .child(
                Button::new("other-time", t!("outbox.other_time"))
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.ask_time(cx))),
            )
            .child(
                Button::new("at-once", t!("compose.at_once"))
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tools_mut().plan_for(None, cx);
                        cx.notify();
                    })),
            ),
    )
}

/// The words on "Send". `is_held` while the review has something to say.
pub fn send_words<T: Editor>(editor: &T, is_held: bool) -> String {
    match (is_held, editor.tools().plan) {
        (true, _) => t!("compose.send_anyway"),
        (false, Some(_)) => t!("outbox.plan"),
        (false, None) => t!("action.send"),
    }
    .into_owned()
}
