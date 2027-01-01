//! The left side of the preview: the pack that parts, and exactly the mails
//! that the line on the right stands for.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, SharedString, div, prelude::*, px, uniform_list,
};
use rust_i18n::t;

use super::{
    choice::{Choice, Line},
    rows::sun_mark,
    sheet::{Opened, QuietSheet},
    words::why_words,
};
use crate::{
    app::triage::RehearsedMail,
    shared::{
        dates::DateLabel,
        figures::parting,
        palette::Palette,
        plural::plural,
        ui::{IconButton, IconName, TypeScale, Working, dp, inner_ring},
    },
};

const WIDTH: f32 = 420.;
const NARROW: f32 = 300.;
/// The figure that shows how the mails part.
const FIGURE: f32 = 172.;
const ROW: f32 = 44.;

impl QuietSheet {
    pub(super) fn pack_side(
        &self,
        choice: &Choice,
        is_narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = Palette::of(cx);
        let side = pane(is_narrow, cx);
        if let Some(opened) = &self.opened {
            return side.child(self.mail(opened, cx));
        }
        let mails = self.mails();
        let view = cx.entity();
        // A line of a text that is not ticked shows mail that stays.
        let text = match self.line {
            Some(Line::Text(index) | Line::Sentence(index, _)) => Some(index),
            _ => None,
        };
        let goes: Rc<[bool]> = mails.iter().map(|mail| choice.goes(text, mail)).collect();
        let count = plural("list.of_mail", mails.len() as u64);
        let rows = uniform_list("quiet-mails", mails.len(), move |range, _, cx| {
            range
                .map(|index| row(&view, index, &mails[index], goes[index], cx))
                .collect::<Vec<_>>()
        });
        let rows = rows.track_scroll(&self.mails_scroll).size_full();
        side.child(div().h(dp(FIGURE)).flex_none().child(parting(
            self.shown,
            choice.quiet(),
            choice.visible(),
            cx,
        )))
        .child(
            div()
                .h(dp(32.))
                .px(dp(16.))
                .flex()
                .flex_none()
                .items_center()
                .border_y_1()
                .border_color(palette.border)
                .type_note()
                .text_color(palette.muted)
                .child(count),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(self.mails_smooth.wrap_faded(rows, palette.raised)),
        )
    }

    fn mail(&self, opened: &Opened, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let mails = self.mails();
        let (subject, date) = mails
            .get(opened.index)
            .map_or_else(Default::default, |mail| {
                (subject(mail), DateLabel::new(mail.at).exact())
            });
        let text = match &opened.excerpt {
            None => String::new(),
            Some(excerpt) if excerpt.text.is_empty() => t!("quiet.no_text").into_owned(),
            Some(excerpt) => excerpt.text.clone(),
        };
        let back = IconButton::new("quiet-back", IconName::Back, t!("quiet.back"))
            .key("←")
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.focus, cx);
                this.opened = None;
                cx.notify();
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(dp(48.))
                    .px(dp(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(dp(8.))
                    .border_b_1()
                    .border_color(palette.border)
                    .child(back)
                    .child(div().text_color(palette.muted).child(date)),
            )
            .child(
                div()
                    .id(("quiet-mail", opened.index))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(dp(20.))
                    .flex()
                    .flex_col()
                    .gap(dp(12.))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(subject),
                    )
                    .children(opened.excerpt.is_none().then(|| {
                        let words = t!("quiet.reading_mail");
                        Working::new("quiet-mail-reading", words).patient()
                    }))
                    .child(div().flex_none().child(text)),
            )
    }
}

/// The left side, whatever stands in it.
pub(super) fn pane(is_narrow: bool, cx: &gpui::App) -> Div {
    let palette = Palette::of(cx);
    div()
        .w(dp(if is_narrow { NARROW } else { WIDTH }))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .bg(palette.raised)
        .border_r_1()
        .border_color(palette.border)
}

fn subject(mail: &RehearsedMail) -> SharedString {
    if mail.subject.trim().is_empty() {
        t!("mail.no_subject").into_owned().into()
    } else {
        mail.subject.clone().into()
    }
}

fn row(
    view: &Entity<QuietSheet>,
    index: usize,
    mail: &RehearsedMail,
    goes: bool,
    cx: &gpui::App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let date = DateLabel::new(mail.at).short();
    let below = match mail.why {
        Some(why) => format!("{date}, {}", why_words(why, 1)),
        None => format!("{date}, {}", mail.who),
    };
    let subject = subject(mail);
    let view = view.clone();
    div()
        .id(("quiet-mail-row", index))
        .role(gpui::Role::Button)
        .aria_label(format!("{subject}, {below}"))
        .w_full()
        .h(dp(ROW))
        .px(dp(16.))
        .flex()
        .items_center()
        .gap(dp(10.))
        .border_b_1()
        .border_color(palette.border)
        .hover(|style| style.bg(palette.hover))
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
        .on_click(move |_, window, cx| {
            view.update(cx, |this, cx| {
                // This line goes away, and the keys must not go with it.
                window.focus(&this.focus, cx);
                this.open_mail(index, cx);
            });
        })
        .child(
            div()
                .w(px(6.))
                .flex_none()
                .when(!goes, |this| this.child(sun_mark(palette))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(subject))
                .child(
                    div()
                        .truncate()
                        .type_note()
                        .text_color(palette.muted)
                        .child(below),
                ),
        )
        .into_any_element()
}
