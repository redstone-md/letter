//! "From …": every own address, one click away.

use gpui::{Context, Div, SharedString, deferred, div, prelude::*, px};
use rust_i18n::t;

use super::Composer;
use crate::{
    accounts::account_stamp,
    shared::{
        palette::Palette,
        ui::{IconName, dp, float_shadow, icon, inner_ring},
    },
};

impl Composer {
    pub(super) fn sender_choice(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let sender = self.sender(cx);
        let has_choice = session.own_senders().len() > 1;
        let stamp = session
            .account_with(&sender)
            .and_then(|account| account_stamp(session, &account, 22.));
        let label = t!("compose.from", address = sender).into_owned();
        let line = div()
            .id("sender")
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .h(dp(32.))
            .px(dp(8.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .text_color(palette.muted)
            .children(stamp)
            .child(div().truncate().child(label))
            .when(has_choice, |line| {
                line.cursor_pointer()
                    .hover(|style| style.bg(palette.hover))
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.is_choosing_sender = !this.is_choosing_sender;
                        cx.notify();
                    }))
                    .child(icon(IconName::ChevronDown, dp(16.), palette.ink))
            });
        div()
            .relative()
            .max_w(dp(400.))
            .min_w_0()
            .child(line)
            .when(self.is_choosing_sender, |this| {
                this.child(deferred(self.senders(&sender, cx)))
            })
    }

    fn senders(&self, current: &str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let senders = session.own_senders().into_iter().enumerate();
        let rows: Vec<_> = senders
            .map(|(index, (account, address))| {
                let is_chosen = address.eq_ignore_ascii_case(current);
                let chosen = address.clone();
                div()
                    .id(("own-address", index))
                    .role(gpui::Role::MenuItemRadio)
                    .aria_selected(is_chosen)
                    .h(dp(32.))
                    .px(dp(10.))
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                    .hover(|style| style.bg(palette.hover))
                    .when(is_chosen, |row| row.bg(palette.selected))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.from = Some(chosen.clone());
                        this.is_choosing_sender = false;
                        this.touch(cx);
                    }))
                    .children(account_stamp(session, &account.id, 22.))
                    .child(div().truncate().child(SharedString::from(address)))
            })
            .collect();
        div()
            .id("own-addresses")
            .absolute()
            .top(dp(36.))
            .right_0()
            .w(dp(320.))
            .max_h(dp(360.))
            .overflow_y_scroll()
            .occlude()
            .py(dp(4.))
            .rounded(px(7.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.is_choosing_sender = false;
                cx.notify();
            }))
            .children(rows)
    }
}
