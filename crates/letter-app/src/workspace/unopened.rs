//! Says that a page did not open, above everything else in the window.

use gpui::{AnyElement, ClipboardItem, Context, div, prelude::*, px};
use rust_i18n::t;

use super::Workspace;
use crate::shared::{
    palette::Palette,
    ui::{Button, FaultLine, IconButton, IconName, dp, float_shadow},
    web_page::{forget_unopened, open_page, unopened},
};

impl Workspace {
    pub(super) fn unopened_line(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let page = unopened(cx)?.to_string();
        let copied = page.clone();
        let copy = Button::new("copy-page", t!("page.copy"))
            .small()
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                forget_unopened(cx);
                this.update(cx, |session, cx| session.inform(t!("page.copied"), cx));
            }));
        let again = Button::new("open-page-again", t!("page.again"))
            .small()
            .on_click(move |_, _, cx| open_page(&page, cx));
        let close = IconButton::new("close-page", IconName::Close, t!("action.close"))
            .on_click(|_, _, cx| forget_unopened(cx));
        let buttons = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .child(copy)
            .child(again)
            .child(close);
        let line = div()
            .id("page-unopened")
            .role(gpui::Role::Alert)
            .aria_label(t!("page.unopened").into_owned())
            .occlude()
            .max_w(px(760.))
            .rounded(px(7.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .child(FaultLine::new(t!("page.unopened").into_owned()).action(buttons));
        Some(
            div()
                .absolute()
                .bottom(dp(20.))
                .left_0()
                .w_full()
                .px(dp(20.))
                .flex()
                .justify_center()
                .child(line)
                .into_any_element(),
        )
    }
}
