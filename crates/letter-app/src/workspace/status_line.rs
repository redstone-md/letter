use gpui::{Context, Div, div, prelude::*, px};
use rust_i18n::t;

use super::{ShowSettings, Synchronize, sidebar::Sidebar};
use crate::{
    accounts::{summary, summary_parts},
    session::Page,
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{IconButton, IconName, TOOLTIP_DELAY, Tooltip, TypeScale, dp, inner_ring},
    },
};

impl Sidebar {
    /// The last line of the desk: how far the mailboxes can be trusted.
    /// "Nothing new" means something only if they were read.
    pub(super) fn status_line(&self, is_rail: bool, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let text = summary(session);
        let (count, age) = summary_parts(session);
        let count = if age.is_some() {
            format!("{count},")
        } else {
            count
        };
        let buttons = div()
            .flex()
            .flex_none()
            .when(is_rail, |this| this.flex_col().gap(dp(4.)))
            .child(
                IconButton::new("synchronize", IconName::Refresh, t!("rail.sync"))
                    .key(shortcut("R"))
                    .on_desk()
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Synchronize), cx)),
            )
            .child(
                IconButton::new("settings", IconName::Settings, t!("rail.settings"))
                    .key(shortcut(","))
                    .on_desk()
                    .active(session.page == Page::Settings)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowSettings), cx)),
            );
        let line = div()
            .flex_none()
            .pt(dp(8.))
            .flex()
            .items_center()
            .border_t_1()
            .border_color(palette.desk_line);
        if is_rail {
            return line.justify_center().child(buttons);
        }
        line.child(
            div()
                .id("status")
                .role(gpui::Role::Button)
                .aria_label(text.clone())
                .tooltip_show_delay(TOOLTIP_DELAY)
                .tooltip(Tooltip::of(text, None))
                .flex_1()
                .min_w_0()
                // Three lines of a note, also while fewer are needed.
                .h(dp(50.))
                .pl(dp(10.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .type_note()
                .text_color(palette.desk_muted)
                .hover(|style| style.text_color(palette.desk_text))
                .tab_index(0)
                .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.show(Page::Accounts, cx));
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .child(div().line_clamp(2).child(count))
                        .children(age.map(|age| div().truncate().child(age))),
                ),
        )
        .child(buttons)
    }
}
