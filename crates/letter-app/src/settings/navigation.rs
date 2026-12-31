//! The categories at the left of the settings page.

use gpui::{ClickEvent, Context, Div, SharedString, Stateful, Window, div, prelude::*, px};
use rust_i18n::t;

use super::{SettingsPage, category::Category};
use crate::{
    session::Page,
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, icon, inner_ring},
    },
};

const WIDTH: f32 = 208.;

impl SettingsPage {
    pub(super) fn navigation(&self, cx: &Context<Self>) -> Stateful<Div> {
        let entries = Category::ALL.map(|category| {
            Self::entry(
                category.title(),
                category.symbol(),
                category == self.category,
                cx.listener(move |this, _, _, cx| this.show(category, cx)),
                cx,
            )
        });
        let palette = Palette::of(cx);
        // A narrow sidebar shows no other way to the page of the mailboxes.
        let accounts = Self::entry(
            "view.accounts",
            IconName::Mailboxes,
            false,
            cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.show(Page::Accounts, cx));
            }),
            cx,
        )
        .child(icon(IconName::ChevronRight, dp(12.), palette.muted));
        div()
            .id("settings-categories")
            .overflow_y_scroll()
            .role(gpui::Role::TabList)
            .aria_label(t!("settings.title").into_owned())
            .w(dp(WIDTH))
            .flex_none()
            .h_full()
            .p(dp(12.))
            .flex()
            .flex_col()
            .gap(dp(2.))
            .border_r_1()
            .border_color(palette.border)
            .children(entries)
            .child(
                div()
                    .mt(dp(8.))
                    .pt(dp(8.))
                    .border_t_1()
                    .border_color(palette.border)
                    .child(accounts),
            )
    }

    fn entry(
        name: &'static str,
        symbol: IconName,
        is_current: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let label = SharedString::from(t!(name).into_owned());
        let color = if is_current {
            palette.accent
        } else {
            palette.muted
        };
        div()
            .id(name)
            .debug_selector(|| name.into())
            .role(gpui::Role::Tab)
            .aria_label(label.clone())
            .aria_selected(is_current)
            .h(dp(34.))
            .w_full()
            .px(dp(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(10.))
            .rounded(px(7.))
            .type_body()
            .when(is_current, |this| {
                this.bg(palette.selected)
                    .font_weight(gpui::FontWeight::MEDIUM)
            })
            .when(!is_current, |this| {
                this.hover(|style| style.bg(palette.raised))
            })
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(on_click)
            .child(icon(symbol, dp(16.), color))
            .child(div().flex_1().min_w_0().truncate().child(label))
    }
}
