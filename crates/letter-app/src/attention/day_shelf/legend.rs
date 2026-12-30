//! The numbers below the shelf. They add up, and each one shows its sheets.

use gpui::{Context, Div, FontWeight, Hsla, Rems, Stateful, div, prelude::*, px};
use letter_core::Place;
use rust_i18n::t;

use super::DayShelf;
use crate::{
    accounts::summary,
    shared::{
        dates::DateLabel,
        palette::Palette,
        phrase::colon,
        plural::{grouped, plural, plural_with},
        ui::{IconButton, IconName, TypeScale, dp, inner_ring},
    },
};

/// The least that a number needs. No digit is wider.
fn room_of(number: &str) -> Rems {
    dp(10. * number.chars().count() as f32)
}

fn is_always_told(place: Place) -> bool {
    matches!(place, Place::NeedsMe | Place::Unclear)
}

/// The name of a place as it stands after a number.
pub(super) fn word(place: Place, count: u64) -> String {
    let key = match place {
        Place::NeedsMe => "needs_me",
        Place::Unclear => "unclear",
        Place::Later => "later",
        Place::Ordinary => "ordinary",
        Place::Quiet => "quiet",
        Place::Spam => "spam",
    };
    plural(&format!("shelf.{key}"), count)
}

impl DayShelf {
    /// The places with their numbers. Empty ones are left out, but zero is an
    /// answer to "does anything need me?".
    fn counts(&self) -> impl Iterator<Item = (Place, u64)> {
        let counts = Place::ALL.map(|place| (place, self.board.day.count(place)));
        counts
            .into_iter()
            .filter(|(place, count)| *count > 0 || is_always_told(*place))
    }

    /// Whether the line has a number for this place.
    pub(super) fn has_term(&self, place: Place) -> bool {
        !self.mails.is_empty() && (is_always_told(place) || self.board.day.count(place) > 0)
    }

    fn total(&self) -> (String, String) {
        let count = self.mails.len() as u64;
        let time = DateLabel::new(self.board.day.since).time();
        let words = plural_with("shelf.total", count, &[("time", &time)]);
        (grouped(count), words)
    }

    /// The whole shelf as one sentence for screen readers.
    pub(super) fn sentence(&self) -> String {
        let (count, words) = self.total();
        let parts: Vec<_> = self
            .counts()
            .map(|(place, count)| format!("{} {}", grouped(count), word(place, count)))
            .collect();
        colon(format!("{count} {words}"), parts.join(", "))
    }

    pub(super) fn legend(&self, is_folded: bool, has_room: bool, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let line = div()
            .h(dp(34.))
            .w_full()
            .flex()
            .flex_none()
            .items_center()
            .type_body()
            .whitespace_nowrap()
            .text_color(palette.desk_muted);
        let (count, words) = self.total();
        let line = if self.mails.is_empty() {
            let time = DateLabel::new(self.board.day.since).time();
            let unexamined = self.session.read(cx).presence.unexamined.count;
            // What came and could not be examined has no sheet yet.
            let words = if unexamined > 0 {
                plural("claim.unexamined", unexamined as u64)
            } else {
                t!("shelf.none", time = time).into_owned()
            };
            line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.desk_text)
                    .child(words),
            )
            // Whether nothing came or nothing was read makes the difference.
            .child(div().flex_none().child(summary(self.session.read(cx))))
        } else {
            line.child(
                div()
                    // These words say the least, so they give way first.
                    .flex_shrink(1000.)
                    .min_w(room_of(&count))
                    .flex()
                    .gap(dp(4.))
                    .text_color(palette.desk_text)
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(count),
                    )
                    .child(div().min_w_0().truncate().child(words)),
            )
            .child(div().flex_none().pl(dp(8.)).pr(dp(4.)).child("="))
            .child(
                div()
                    .flex_auto()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .children(
                        self.counts()
                            .map(|(place, count)| self.term(place, count, cx)),
                    ),
            )
        };
        line.children(has_room.then(|| self.fold_button(is_folded, cx)))
    }

    fn fold_button(&self, is_folded: bool, cx: &Context<Self>) -> IconButton {
        // Two names, so that the hint of the one goes away with it.
        let (id, icon, label) = if is_folded {
            ("show-shelf", IconName::ChevronUp, t!("shelf.show"))
        } else {
            ("fold-shelf", IconName::ChevronDown, t!("shelf.fold"))
        };
        IconButton::new(id, icon, label)
            .on_desk()
            .on_click(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.toggle_shelf(cx));
            }))
    }

    /// A number with its place. The pointer shows its sheets, a click keeps
    /// them until the next one. Without room for all, the words get shorter:
    /// a number that is cut off would make the sum wrong.
    fn term(&self, place: Place, count: u64, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let is_pinned = self.pinned == Some(place);
        let words = word(place, count);
        let number = grouped(count);
        div()
            .id(("term", place.code() as usize))
            .role(gpui::Role::Button)
            .aria_label(format!("{number} {words}"))
            .aria_selected(is_pinned)
            .h(dp(28.))
            // Air and the sheet stand beside it.
            .min_w(room_of(&number) + dp(28.))
            .px(dp(8.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .rounded(px(6.))
            .when(is_pinned, |this| this.bg(palette.desk_selected))
            .when(!is_pinned, |this| {
                this.hover(|style| style.bg(palette.desk_hover))
            })
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_hover(cx.listener(move |this, is_over: &bool, _, cx| {
                if *is_over {
                    this.previewed = Some(place);
                } else if this.previewed == Some(place) {
                    this.previewed = None;
                }
                this.ask(cx);
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pinned = (this.pinned != Some(place)).then_some(place);
                this.ask(cx);
            }))
            .child(glyph(place, &palette))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.desk_text)
                    .child(number),
            )
            .child(div().min_w_0().truncate().child(words))
    }
}

/// The sheet of a place, as small as a letter.
fn glyph(place: Place, palette: &Palette) -> Div {
    let sheet = |height: f32, color: Hsla| div().w(px(4.)).h(dp(height)).bg(color);
    let frame =
        |height: f32, color: Hsla| div().w(px(5.)).h(dp(height)).border_1().border_color(color);
    let row = div().flex_none();
    match place {
        Place::NeedsMe => row.child(sheet(16., palette.sun)),
        Place::Unclear => row
            .h(dp(14.))
            .flex()
            .flex_col()
            .justify_between()
            .children((0..3).map(|_| sheet(3.5, palette.desk_text))),
        Place::Later => row.child(frame(12., palette.desk_text)),
        Place::Ordinary => row.child(sheet(10., palette.desk_text.opacity(0.8))),
        Place::Quiet => row.child(sheet(6., palette.desk_muted.opacity(0.7))),
        Place::Spam => row.child(frame(7., palette.desk_muted)),
    }
}
