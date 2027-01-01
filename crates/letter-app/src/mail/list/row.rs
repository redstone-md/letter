use gpui::{App, ClickEvent, Div, Entity, Window, div, prelude::*, px};
use letter_mail::MessageSummary;
use rust_i18n::t;

use super::{
    quick_actions::quick_actions,
    row_parts::{Parts, RowStyle},
    slots::Fact,
};
use crate::{
    at_hand::{AtHand, AtHandButton},
    session::{RowFacts, Session},
    shared::{
        palette::Palette,
        ui::{Hover, Tick, TypeScale, dp, inner_ring},
    },
};

const DOT: f32 = 7.;
const BOX: f32 = 16.;

/// One message in the list.
#[derive(IntoElement)]
pub struct MessageRow {
    pub session: Entity<Session>,
    pub message: MessageSummary,
    pub facts: RowFacts,
    pub style: RowStyle,
    pub is_current: bool,
    pub is_ticked: bool,
}

impl MessageRow {
    /// Sender, subject and preview, fact, marks, time.
    fn wide(&self, parts: Parts, is_over: bool, cx: &App) -> Div {
        let is_waiting = parts.is_waiting;
        // Without a day above it, a row may have to name the year.
        let time = if self.style.is_under_day { 62. } else { 96. };
        let ends = if is_over {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(12.))
                .children(parts.fact.filter(|_| is_waiting))
                .child(quick_actions(&self.session, &self.message, cx))
        } else {
            div()
                .flex()
                .flex_none()
                .items_center()
                .children(parts.fact)
                .child(parts.marks.min_w(dp(62.)))
                .child(parts.time.w(dp(time)).text_right())
        };
        div()
            .size_full()
            .pl(dp(62.))
            .pr(dp(24.))
            .flex()
            .items_center()
            .gap(dp(14.))
            .child(parts.mark)
            .child(
                parts
                    .sender
                    .w(dp(if self.style.is_cramped { 150. } else { 162. }))
                    .flex_none(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(dp(10.))
                    .overflow_hidden()
                    .child(parts.subject.flex_none().max_w_full())
                    .when(!self.style.is_cramped, |this| this.child(parts.preview)),
            )
            .children(parts.at_hand)
            .child(ends)
    }

    /// Two lines beside an open mail, or three with a preview.
    fn narrow(&self, parts: Parts, is_over: bool, cx: &App) -> Div {
        let is_waiting = parts.is_waiting;
        let line = || div().flex().items_center().gap(dp(8.));
        let end = if is_over {
            line()
                .flex_none()
                .children(parts.fact.filter(|_| is_waiting))
                .child(quick_actions(&self.session, &self.message, cx))
        } else {
            line().flex_none().children(parts.fact).child(parts.marks)
        };
        div()
            .size_full()
            .pl(dp(28.))
            .pr(dp(12.))
            .flex()
            .flex_col()
            .justify_center()
            .child(
                line()
                    .child(parts.sender.flex_1().min_w_0())
                    .when(!is_over, |this| this.child(parts.time.type_note())),
            )
            .child(
                line()
                    .h(dp(22.))
                    .child(parts.subject.flex_1().min_w_0())
                    .children(parts.at_hand.and_then(AtHandButton::short))
                    .child(end),
            )
            .when(!self.style.is_compact, |this| {
                this.child(parts.preview.flex_none().type_note())
            })
    }

    /// The row as one sentence for screen readers.
    fn sentence(&self, fact: Option<Fact>) -> String {
        let unread = (!self.message.state.seen).then(|| t!("list.unread").into_owned());
        [
            fact.map(Fact::words),
            unread,
            Some(self.name()),
            Some(self.subject().to_string()),
            Some(self.style.time(self.message.id)),
            self.facts.at_hand.as_ref().map(AtHand::words),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

impl MessageRow {
    /// The box that ticks the row. It takes no room, so nothing moves.
    fn tick(&self) -> impl IntoElement + use<> {
        let (session, id) = (self.session.clone(), self.message.id);
        let (left, top) = if self.style.is_wide {
            (33., (self.style.height() - BOX) / 2.)
        } else {
            (7., 11.)
        };
        div()
            .absolute()
            .left(dp(left))
            .top(dp(top))
            .child(Tick::new(
                "tick",
                t!("list.tick").into_owned(),
                self.is_ticked,
                move |_, _, cx| {
                    // The row below would open the message.
                    cx.stop_propagation();
                    session.update(cx, |session, cx| session.toggle_selected(id, cx));
                },
            ))
    }

    fn dot(&self, palette: Palette) -> Div {
        let (left, top) = if self.style.is_wide {
            (18., (self.style.height() - DOT) / 2.)
        } else {
            (12., 15.)
        };
        div()
            .absolute()
            .left(dp(left))
            .top(dp(top))
            .size(px(DOT))
            .rounded_full()
            .bg(palette.text)
    }
}

impl RenderOnce for MessageRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let element_id = ("message", self.message.id.0 as u64).into();
        let hover = Hover::new(&element_id, window, cx);
        let (session, id) = (self.session.clone(), self.message.id);
        let fact = Fact::of(&self.message, &self.facts, session.read(cx));
        let parts = self.parts(fact, cx);
        let has_box = hover.is_over() || self.style.has_boxes;
        // In the narrow form the box stands where the dot was.
        let has_dot = !self.message.state.seen && (self.style.is_wide || !has_box);
        let is_marked = self.is_current || self.is_ticked;
        hover
            .track(
                div()
                    .id(element_id)
                    .debug_selector(|| format!("mail {}", id.0)),
            )
            .role(gpui::Role::ListItem)
            .aria_label(self.sentence(fact))
            .aria_selected(self.is_ticked || self.is_current)
            .relative()
            .w_full()
            .h(dp(self.style.height()))
            .type_body()
            .border_b_1()
            .border_color(palette.border)
            .when(!is_marked, |this| {
                this.hover(|style| style.bg(palette.hover))
            })
            .when(is_marked, |this| this.bg(palette.selected))
            .when(
                self.is_current && window.last_input_was_keyboard(),
                |this| this.shadow(inner_ring(palette.accent)),
            )
            .on_click(move |event: &ClickEvent, _, cx| {
                let modifiers = event.modifiers();
                session.update(cx, |session, cx| {
                    if modifiers.shift {
                        session.select_up_to(id, cx);
                    } else if modifiers.secondary(cx) {
                        session.toggle_selected(id, cx);
                    } else {
                        session.open_listed(id, cx);
                    }
                });
            })
            .children(fact.and_then(Fact::edge))
            .when(has_dot, |this| this.child(self.dot(palette)))
            .when(has_box, |this| this.child(self.tick()))
            .child(if self.style.is_wide {
                self.wide(parts, hover.is_over(), cx)
            } else {
                self.narrow(parts, hover.is_over(), cx)
            })
    }
}
