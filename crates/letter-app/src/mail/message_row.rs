use gpui::{App, Div, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_attention::MailKind;
use letter_mail::MessageSummary;
use rust_i18n::t;

use super::{
    quick_actions::quick_actions,
    row_slots::{Fact, sender_mark},
};
use crate::{
    accounts::account_stamp,
    session::{RowFacts, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Hover, IconName, TypeScale, dp, icon, inner_ring},
    },
};

/// How rows are drawn; the same for the whole list.
#[derive(Debug, Clone, Copy)]
pub struct RowStyle {
    /// One line across the window instead of two beside a mail.
    pub is_wide: bool,
    pub is_compact: bool,
    /// Marks the account, for lists that mix several.
    pub shows_account: bool,
    /// The day stands above, so a row needs only the time.
    pub is_under_day: bool,
    /// The window is narrow: the preview goes before anything else.
    pub is_cramped: bool,
}

impl RowStyle {
    /// In units of the text size, see `dp`.
    pub fn height(self) -> f32 {
        match (self.is_wide, self.is_compact) {
            (true, true) => 36.,
            (true, false) => 44.,
            (false, true) => 56.,
            (false, false) => 72.,
        }
    }
}

/// One message in the list.
#[derive(IntoElement)]
pub struct MessageRow {
    pub session: Entity<Session>,
    pub message: MessageSummary,
    pub facts: RowFacts,
    pub style: RowStyle,
    pub is_current: bool,
}

/// What both forms of a row are made of.
struct Parts {
    mark: gpui::AnyElement,
    sender: Div,
    subject: Div,
    preview: Div,
    fact: Option<gpui::AnyElement>,
    /// The fact is the time that is left, which stays in sight under the
    /// pointer.
    is_waiting: bool,
    /// Paperclip, star and stamp.
    marks: Div,
    time: Div,
}

impl MessageRow {
    fn subject(&self) -> SharedString {
        if self.message.subject.is_empty() {
            t!("mail.no_subject").into_owned().into()
        } else {
            self.message.subject.clone().into()
        }
    }

    fn time(&self) -> String {
        let date = DateLabel::new(self.message.arrival.at.unwrap_or(self.message.sent_at));
        if self.style.is_under_day {
            date.time()
        } else {
            date.short()
        }
    }

    fn parts(&self, fact: Option<Fact>, cx: &App) -> Parts {
        let palette = Palette::of(cx);
        let message = &self.message;
        let name = message.from.display_name().to_owned();
        let is_unread = !message.state.seen;
        // Bold is for what a person wrote or what waits, not for every notice.
        let is_waiting = matches!(fact, Some(Fact::Waits(_)));
        let is_strong = is_unread && (self.facts.kind == MailKind::Person || is_waiting);
        let weight = if is_strong {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        let stamp = self
            .style
            .shows_account
            .then(|| account_stamp(self.session.read(cx), &message.account, 22.))
            .flatten();
        Parts {
            mark: sender_mark(
                &name,
                self.facts,
                matches!(fact, Some(Fact::Check | Fact::SetAside)),
                cx,
            ),
            sender: div().truncate().font_weight(weight).child(name),
            subject: div()
                .truncate()
                .when(is_unread && is_waiting, |this| {
                    this.font_weight(FontWeight::SEMIBOLD)
                })
                .child(self.subject()),
            preview: div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(palette.muted)
                .child(message.preview.clone()),
            fact: fact.map(|fact| fact.show(cx)),
            is_waiting,
            marks: div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap(dp(8.))
                .when(message.state.flagged, |this| {
                    this.child(icon(IconName::Star, dp(16.), palette.accent))
                })
                .when(message.has_attachments, |this| {
                    this.child(icon(IconName::Paperclip, dp(16.), palette.muted))
                })
                .children(stamp),
            time: div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(palette.muted)
                .child(self.time()),
        }
    }

    /// Sender, subject and preview, fact, marks, time.
    fn wide(&self, parts: Parts, is_over: bool, cx: &App) -> Div {
        let is_waiting = parts.is_waiting;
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
                .child(parts.time.w(dp(62.)).text_right())
        };
        div()
            .size_full()
            .pl(dp(38.))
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
            Some(self.message.from.display_name().to_owned()),
            Some(self.subject().to_string()),
            Some(self.time()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

impl RenderOnce for MessageRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        const DOT: f32 = 7.;
        let palette = Palette::of(cx);
        let element_id = ("message", self.message.id.0 as u64).into();
        let hover = Hover::new(&element_id, window, cx);
        let (session, id) = (self.session.clone(), self.message.id);
        let fact = Fact::of(&self.message, self.facts, session.read(cx));
        let parts = self.parts(fact, cx);
        let dot_top = if self.style.is_wide {
            (self.style.height() - DOT) / 2.
        } else {
            15.
        };
        hover
            .track(div().id(element_id))
            .role(gpui::Role::ListItem)
            .aria_label(self.sentence(fact))
            .aria_selected(self.is_current)
            .relative()
            .w_full()
            .h(dp(self.style.height()))
            .type_body()
            .border_b_1()
            .border_color(palette.border)
            .when(!self.is_current, |this| {
                this.hover(|style| style.bg(palette.hover))
            })
            .when(self.is_current, |this| {
                this.bg(palette.selected)
                    .when(window.last_input_was_keyboard(), |this| {
                        this.shadow(inner_ring(palette.accent))
                    })
            })
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.open_message(id, cx));
            })
            .children(fact.and_then(Fact::edge))
            .when(!self.message.state.seen, |this| {
                this.child(
                    div()
                        .absolute()
                        .left(dp(if self.style.is_wide { 18. } else { 12. }))
                        .top(dp(dot_top))
                        .size(px(DOT))
                        .rounded_full()
                        .bg(palette.text),
                )
            })
            .child(if self.style.is_wide {
                self.wide(parts, hover.is_over(), cx)
            } else {
                self.narrow(parts, hover.is_over(), cx)
            })
    }
}
