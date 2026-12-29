//! One unclear mail: who, what is not clear about it, and its text.

use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, StyledText, Window, canvas, div,
    prelude::*, px,
};
use rust_i18n::t;

use super::{
    super::{reason_list::doubts, unclear_row::subject},
    UnclearPage,
};
use crate::{
    accounts::account_stamp,
    session::attention_state::UnclearRow,
    shared::{
        dates::DateLabel,
        palette::Palette,
        phrase::list,
        ui::{Avatar, IconName, TypeScale, dp, icon, lines_of, pen_stroke},
    },
};

/// In units of the text size, see `dp`.
const COLUMN: f32 = 760.;
/// From this width of the window on the doubts stand beside the text.
const ROOMY: f32 = 1400.;
const ASIDE: f32 = 360.;

impl UnclearPage {
    pub(super) fn single(
        &self,
        row: &UnclearRow,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let width = window.viewport_size().width / window.rem_size() * 16.;
        let is_wide = width >= ROOMY;
        let palette = Palette::of(cx);
        let line = || div().w_full().h(px(1.)).bg(palette.border);
        let content = div()
            .id("unclear-mail")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .items_start()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(dp(COLUMN))
                    .px(dp(24.))
                    .pt(dp(20.))
                    .pb(dp(24.))
                    .flex()
                    .flex_col()
                    .gap(dp(12.))
                    .child(div().type_title().child(subject(row)))
                    .child(self.sender(row, cx))
                    .child(line())
                    .when(!is_wide, |this| {
                        this.child(doubts(row, cx).type_body()).child(line())
                    })
                    .child(self.text(row, cx)),
            )
            // The room beside the text is for what the decision is about.
            .when(is_wide, |this| {
                this.child(
                    div()
                        .flex_none()
                        .w(dp(ASIDE))
                        .mt(dp(20.))
                        .pl(dp(20.))
                        .border_l_1()
                        .border_color(palette.border)
                        .child(doubts(row, cx).type_body()),
                )
            });
        self.smooth
            .wrap_faded(content, Palette::of(cx).surface)
            .into_any_element()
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
        let words = SharedString::from(excerpt.text.clone());
        let marks = excerpt.marks.clone();
        let text = StyledText::new(words.clone());
        let layout = text.layout().clone();
        let strokes = canvas(
            |_, _, _| {},
            // The text was measured by now, and is drawn above.
            move |_, (), window, cx| {
                for line in marks
                    .iter()
                    .flat_map(|mark| lines_of(&layout, &words, mark))
                {
                    pen_stroke(line, false, window, cx);
                }
            },
        );
        let text = div()
            .relative()
            .child(strokes.absolute().inset_0().size_full())
            .child(text);
        div()
            .flex()
            .flex_col()
            .gap(dp(12.))
            .child(div().type_letter().child(text))
            .when(excerpt.is_cut, |this| {
                this.child(note(t!("unclear.cut").into_owned()))
            })
            .when(!excerpt.domains.is_empty(), |this| {
                let domains = list(&excerpt.domains);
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
