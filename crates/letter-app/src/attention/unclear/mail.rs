//! One unclear mail: who, what is not clear about it, and its text.

use gpui::{
    AnyElement, Context, Div, FontWeight, HighlightStyle, SharedString, StyledText, div,
    prelude::*, px,
};
use rust_i18n::t;

use super::{
    super::{reasons::unclear_words, unclear_row::subject},
    UnclearPage,
};
use crate::{
    accounts::account_stamp,
    session::attention_state::UnclearRow,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Avatar, IconName, TypeScale, dp, icon},
    },
};

/// In units of the text size, see `dp`.
const COLUMN: f32 = 760.;

impl UnclearPage {
    pub(super) fn single(&self, row: &UnclearRow, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let line = || div().w_full().h(px(1.)).bg(palette.border);
        let content = div()
            .id("unclear-mail")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .max_w(dp(COLUMN))
                    .px(dp(32.))
                    .pt(dp(20.))
                    .pb(dp(24.))
                    .flex()
                    .flex_col()
                    .gap(dp(12.))
                    .child(div().type_title().child(subject(row)))
                    .child(self.sender(row, cx))
                    .child(line())
                    .child(doubts(row, cx))
                    .child(line())
                    .child(self.text(row, cx)),
            );
        self.smooth.wrap(content).into_any_element()
    }

    fn sender(&self, row: &UnclearRow, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let account = session.account(&row.account);
        let account = account.map_or_else(String::new, |account| account.address.clone());
        let who = div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(
                div()
                    .max_w_1_2()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.who.clone()),
            )
            // The address is always visible: a name proves nothing.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.muted)
                    .child(row.address.clone()),
            );
        div()
            .flex()
            .items_center()
            .gap(dp(12.))
            .type_body()
            .child(Avatar::new(row.who.clone(), 36.))
            .child(
                div().flex_1().min_w_0().child(who).child(
                    div()
                        .truncate()
                        .text_color(palette.muted)
                        .child(t!("unclear.to", account = account).into_owned()),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(palette.muted)
                    .child(DateLabel::new(row.at).moment()),
            )
            .children(account_stamp(session, &row.account, 22.))
    }

    fn text(&self, row: &UnclearRow, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let note = |text: String| div().type_body().text_color(palette.muted).child(text);
        let Some(excerpt) = self.texts.get(&row.id) else {
            // The beginning is known already, so nothing flickers.
            return div().type_letter().child(row.preview.clone());
        };
        if excerpt.text.is_empty() {
            return note(t!("unclear.no_text").into_owned());
        }
        let mark = HighlightStyle {
            background_color: Some(palette.pen),
            ..HighlightStyle::default()
        };
        let marks: Vec<_> = excerpt
            .marks
            .iter()
            .map(|range| (range.clone(), mark))
            .collect();
        let text = StyledText::new(SharedString::from(excerpt.text.clone())).with_highlights(marks);
        div()
            .flex()
            .flex_col()
            .gap(dp(12.))
            .child(div().type_letter().child(text))
            .when(excerpt.is_cut, |this| {
                this.child(note(t!("unclear.cut").into_owned()))
            })
            .when(!excerpt.domains.is_empty(), |this| {
                let domains = excerpt.domains.join(", ");
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(dp(8.))
                        .child(icon(IconName::Link, dp(16.), palette.muted))
                        .child(note(t!("unclear.links", domains = domains).into_owned())),
                )
            })
    }
}

/// Every reason why it is not clear.
fn doubts(row: &UnclearRow, cx: &Context<UnclearPage>) -> Div {
    let palette = Palette::of(cx);
    let words = unclear_words(row).into_iter().map(|words| {
        div()
            .flex()
            .gap(dp(10.))
            .child(
                div()
                    .pt(dp(2.))
                    .child(icon(IconName::Question, dp(16.), palette.ink)),
            )
            .child(div().flex_1().min_w_0().child(words))
    });
    div()
        .flex()
        .flex_col()
        .gap(dp(6.))
        .type_body()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(t!("unclear.why").into_owned()),
        )
        .children(words)
}
