//! "Where is your mail?": the address, or else the service by name.

use gpui::{App, Context, Div, FontWeight, Stateful, Window, div, prelude::*, px};
use rust_i18n::t;

use super::{
    MailPage, Welcome,
    frame::{Page, heading},
};
use crate::{
    accounts::{ProviderChoice, TILES},
    attention::TextLink,
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TallStamp, TypeScale, dp, focus_ring, tall_field},
    },
};

impl Welcome {
    pub(super) fn where_from(&self, window: &Window, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let import = self.import.read(cx);
        let has_nothing =
            import.was_searched() && !import.is_searching() && import.not_taken().is_empty();
        let is_known = !import.found(cx).is_empty();
        let hint = t!("welcome.where.hint");
        let hint = if has_nothing && !is_known && !self.has_mailboxes(cx) {
            format!("{} {hint}", t!("welcome.where.none"))
        } else {
            hint.into_owned()
        };
        // Found after the user went on, or left for another mailbox.
        let offer = self.can_bring_over(cx).then(|| {
            let programs = self.import.read(cx).programs().join(", ");
            let words = t!("welcome.found.offer", program = programs).into_owned();
            let open = cx.listener(|this: &mut Self, _, _, cx| {
                let page = if this.has_moved {
                    MailPage::Moving
                } else {
                    MailPage::Found
                };
                this.show_page(page, cx);
            });
            TextLink::new("offer", words, open)
        });
        let field = div()
            .mt(dp(20.))
            .child(
                div()
                    .type_note()
                    .text_color(palette.muted)
                    .child(t!("welcome.where.address").into_owned()),
            )
            .child(
                div()
                    .mt(dp(4.))
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(div().flex_1().min_w_0().child(tall_field(
                        &self.address,
                        Some(IconName::Mail),
                        None,
                        window,
                        cx,
                    )))
                    .child(
                        Button::new("find", t!("welcome.where.go"))
                            .primary()
                            .large()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.find_service(window, cx);
                            })),
                    ),
            )
            .children(self.is_no_address.then(|| {
                div()
                    .id("no-address")
                    .role(gpui::Role::Alert)
                    .mt(dp(4.))
                    .type_note()
                    .text_color(palette.signal)
                    .child(t!("welcome.where.no_address").into_owned())
            }));
        let tiles = TILES.chunks(4).enumerate().map(|(row, tiles)| {
            let tiles = tiles.iter().enumerate();
            div()
                .flex()
                .gap(dp(8.))
                .children(tiles.map(|(column, choice)| self.tile(row * 4 + column, *choice, cx)))
        });
        let has_data = self.session.read(cx).has_own_data();
        let copy = has_data.then(|| {
            TextLink::new(
                "from-letter",
                t!("welcome.where.copy"),
                cx.listener(|this, _, _, cx| this.session.update(cx, Session::choose_import)),
            )
            .icon(IconName::Import)
        });
        let links = div()
            .mt(dp(16.))
            .flex()
            .flex_col()
            .items_start()
            .gap(dp(4.))
            .children(offer)
            .children(copy);
        let content = div()
            .child(heading(
                t!("welcome.where.title").into_owned(),
                Some(hint),
                cx,
            ))
            .child(field)
            .child(
                div()
                    .mt(dp(24.))
                    .mb(dp(8.))
                    .text_color(palette.muted)
                    .child(t!("welcome.where.or").into_owned()),
            )
            .child(div().flex().flex_col().gap(dp(8.)).children(tiles))
            .child(links)
            .children((!is_known).then(|| self.left_behind(cx)).flatten());
        Page::new(content).out(self.out_words(cx), |this, _, cx| this.put_off(cx))
    }

    pub(super) fn has_mailboxes(&self, cx: &App) -> bool {
        !self.session.read(cx).accounts.is_empty()
    }

    /// The way past this step: later, or on for somebody who has mail here.
    pub(super) fn out_words(&self, cx: &App) -> String {
        if self.has_mailboxes(cx) || self.has_moved {
            t!("welcome.setup.later").into_owned()
        } else {
            t!("welcome.setup.leave").into_owned()
        }
    }

    fn tile(&self, index: usize, choice: ProviderChoice, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let label = choice.label();
        div()
            .id(("tile", index))
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .when_some(self.stops.get(index), |tile, stop| tile.track_focus(stop))
            .h(dp(104.))
            .flex_1()
            .flex_basis(px(0.))
            .min_w_0()
            .pt(dp(14.))
            .px(dp(12.))
            .pb(dp(12.))
            .flex()
            .flex_col()
            .justify_between()
            .items_start()
            .rounded(px(10.))
            .border_1()
            .border_color(palette.border_strong)
            .bg(palette.surface)
            .font_weight(FontWeight::MEDIUM)
            .hover(|style| style.bg(palette.hover).border_color(palette.bar))
            .active(|style| style.bg(palette.selected))
            .focus_visible(|style| style.shadow(focus_ring(palette.accent, palette.surface)))
            .on_click(cx.listener(move |this, _, _, cx| this.choose_service(choice, cx)))
            .child(TallStamp::new(choice.letters, choice.color(), 30., 36.))
            .child(
                div()
                    .w_full()
                    .line_height(dp(18.))
                    .line_clamp(2)
                    .child(label),
            )
    }
}
