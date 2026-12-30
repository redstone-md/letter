//! The copies of the cases beside the data, each with the way back to it.

use gpui::{Context, Div, div, prelude::*};
use letter_work::{CopyKind, WorkCopy};
use rust_i18n::t;

use super::section::{DataSection, hint};
use crate::{
    settings::row::row,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, TypeScale, dp},
    },
};

impl DataSection {
    pub(super) fn copies(&self, cx: &Context<Self>) -> Div {
        let copies = &self.session.read(cx).upkeep.seen.copies;
        let title = t!("data.copies").into_owned();
        if copies.is_empty() {
            return row(title, Some(hint("data.no_copies")), div(), cx);
        }
        let label = if self.lists_copies {
            t!("data.hide_copies")
        } else {
            t!("data.show_copies")
        };
        let show = Button::new("list-copies", label).on_click(cx.listener(|this, _, _, cx| {
            this.lists_copies = !this.lists_copies;
            cx.notify();
        }));
        let rows = copies.iter().enumerate();
        let rows = rows.map(|(index, copy)| self.copy(index, copy, cx));
        div()
            .child(row(title, Some(hint("data.copies_hint")), show, cx))
            .when(self.lists_copies, |this| {
                this.child(div().id("copies").role(gpui::Role::List).children(rows))
            })
    }

    fn copy(&self, index: usize, copy: &WorkCopy, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let kind = match copy.kind {
            CopyKind::Day => None,
            CopyKind::BeforeChange => Some(t!("data.copy_before_change")),
            CopyKind::BeforeGoingBack => Some(t!("data.copy_before_back")),
        };
        let asked = copy.clone();
        let back = Button::new(("go-back", index), t!("data.go_back"))
            .small()
            .on_click(cx.listener(move |this, _, _, cx| {
                let copy = asked.clone();
                this.session
                    .update(cx, |session, cx| session.ask_to_go_back(copy, cx));
            }));
        div()
            .min_h(dp(40.))
            .pl(dp(12.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .border_b_1()
            .border_color(palette.border)
            .child(DateLabel::new(copy.taken).full())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .type_note()
                    .text_color(palette.muted)
                    .children(kind.map(std::borrow::Cow::into_owned)),
            )
            .child(back)
    }
}
