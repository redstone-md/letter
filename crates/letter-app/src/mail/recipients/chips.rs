use gpui::{Context, Stateful, div, prelude::*, px};
use rust_i18n::t;

use super::RecipientField;
use crate::{
    session::writing::checks::is_address,
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, Tooltip, dp, inner_ring},
    },
};

impl RecipientField {
    /// One person, always with the full address. What is no address stands in
    /// the colour of faults.
    pub(super) fn chip(&self, index: usize, cx: &Context<Self>) -> Stateful<gpui::Div> {
        let palette = Palette::of(cx);
        let person = &self.people[index];
        let is_broken = !is_address(&person.email);
        let is_open = self.card.as_ref().is_some_and(|(open, _)| *open == index);
        let has_name = !person.name.is_empty() && !person.is(&person.name);
        let remove = IconButton::new(
            ("remove-person", index),
            IconName::Close,
            t!("recipients.remove", name = person.display_name()),
        )
        .on_click(cx.listener(move |this, _, _, cx| this.remove(index, cx)));
        div()
            .id(("recipient", index))
            .role(gpui::Role::Button)
            .aria_label(person.typed())
            .h(dp(26.))
            .max_w_full()
            .pl(dp(8.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .rounded(px(5.))
            .bg(if is_open {
                palette.selected
            } else {
                palette.raised
            })
            .border_1()
            .border_color(if is_broken {
                palette.signal
            } else {
                palette.border
            })
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .when(is_broken, |this| {
                this.text_color(palette.signal)
                    .tooltip(Tooltip::of(t!("recipients.broken").into_owned(), None))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_card(index, window, cx);
            }))
            .when(has_name, |this| {
                this.child(
                    div()
                        .flex_none()
                        .max_w(dp(220.))
                        .truncate()
                        .child(person.name.clone()),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(has_name, |this| this.text_color(palette.muted))
                    .child(person.email.clone()),
            )
            .child(remove)
    }
}
