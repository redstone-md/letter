//! The card of an invitation: when, where, how often, and what changed since
//! the last one (section 5.7).

use gpui::{Context, Div, div, prelude::*};
use letter_core::CalendarMethod;
use rust_i18n::t;

use super::{
    super::{Reader, link_card::trust_words},
    INSET,
    actions::Action,
    frame,
    meeting::Meeting,
};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, icon},
    },
};

/// Anybody can write a title as long as a book.
const TITLE_LINES: usize = 3;

impl Reader {
    pub(in crate::mail) fn meeting_card(&self, meeting: &Meeting, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let part = &meeting.part;
        let muted = |text: String| div().text_color(palette.muted).child(text);
        let title = match (meeting.is_cancelled(), meeting.is_cancellation()) {
            (true, _) => t!("meeting.cancelled"),
            (_, true) => t!("meeting.said_cancelled"),
            _ if part.method == CalendarMethod::Other => t!("meeting.event"),
            _ => t!("meeting.title"),
        };
        let doubt = meeting.is_doubtful().then(|| {
            div()
                .flex()
                .gap(dp(8.))
                .child(icon(IconName::Alert, dp(16.), palette.signal))
                .child(div().flex_1().min_w_0().child(trust_words(meeting.trust)))
        });
        let from = part
            .organiser
            .as_ref()
            .map(|person| muted(t!("meeting.from", who = person.display_name()).into_owned()));
        let when = meeting.when().map(|when| {
            div()
                .type_heading()
                .when(meeting.is_cancelled(), Styled::line_through)
                .child(when)
        });
        let changed = meeting.change_note().map(|note| {
            div()
                .flex()
                .gap(dp(8.))
                .child(icon(IconName::Clock, dp(16.), palette.ink).mt(dp(2.)))
                .child(div().flex_1().min_w_0().child(note))
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(dp(2.))
            .child(muted(title.into_owned()))
            .children(Self::disputed(meeting, cx))
            .children(doubt)
            .child(
                div()
                    .type_heading()
                    .line_clamp(TITLE_LINES)
                    .text_ellipsis()
                    .child(part.title.clone()),
            )
            .children(when)
            .children(meeting.zone_note().map(muted))
            .children(changed)
            .children(meeting.details().map(|details| div().child(details)))
            .children(from)
            .children(Self::meeting_news(meeting, cx));
        let head = div()
            .flex()
            .gap(dp(12.))
            .child(
                div()
                    .pt(dp(2.))
                    .child(icon(IconName::Calendar, dp(16.), palette.ink)),
            )
            .child(words);
        frame(cx).child(
            div()
                .p(dp(14.))
                .pl(dp(INSET))
                .flex()
                .flex_col()
                .gap(dp(12.))
                .child(head)
                .child(Self::meeting_buttons(meeting, cx)),
        )
    }

    fn meeting_buttons(meeting: &Meeting, cx: &Context<Self>) -> Div {
        let message = meeting.message;
        let save = meeting.file.map(|index| {
            Action::new("save-meeting", IconName::Download, t!("meeting.save")).show(
                false,
                cx,
                move |this, _, cx| {
                    this.with_message(message, cx, |session, message, cx| {
                        session.save_attachment(message, index, cx);
                    });
                },
            )
        });
        let answers = Self::meeting_answers(meeting, cx);
        let has_answers = answers.is_some();
        let reply = (!meeting.is_cancelled() && !meeting.is_beside_case).then(|| {
            Action::new("reply-meeting", IconName::Reply, t!("card.reply"))
                .key("R")
                .show(!has_answers, cx, |this, window, cx| {
                    this.focus_reply(window, cx);
                })
        });
        let done = (meeting.is_open && !meeting.is_beside_case).then(|| {
            Action::new("done-meeting", IconName::Check, t!("act.done"))
                .key("D")
                .show(false, cx, |this, _, cx| {
                    this.act(Session::finish_current, cx)
                })
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .children(answers)
            .children(reply)
            .children(save)
            .children(done)
    }
}
