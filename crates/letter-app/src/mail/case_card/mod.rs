//! The case beside its message: until when, what happens otherwise, where to
//! answer, and the words each value was read from (section 5.4).

use chrono::{TimeDelta, Utc};
use gpui::{AnyElement, App, Context, Div, FontWeight, Pixels, div, prelude::*, px};
use letter_attention::{CaseState, ClosedBy, MessageKey};
use letter_mail::Message;
use rust_i18n::t;

use super::{Reader, dossier::CaseFile, link_row::earlier_row, wire::MarkId};
use crate::{
    attention::{answered_words, why_here},
    shared::{
        dates::DateLabel,
        due::span,
        palette::Palette,
        ui::{IconName, Pennant, TypeScale, dp, icon},
    },
};

mod actions;
mod answering;
mod attendance;
mod correction;
mod doubts;
mod facts;
mod input;
mod invitation;
mod meeting;
mod recurrence;
mod rows;
mod short;
mod stripes;
mod time_line;

pub use facts::{Line, lines};
pub use meeting::Meeting;
pub use stripes::air_mail;

pub use self::correction::Editing;

/// Of the corners of a card, its outline included.
const RADIUS: Pixels = px(10.);
/// Height of the pennant on the card.
const PENNANT: f32 = 44.;
/// The words beside values begin here.
const INSET: f32 = 16.;

/// What the user does with the card.
#[derive(Default)]
pub struct CaseCard {
    /// The value under the pointer.
    pub hovered: Option<MarkId>,
    /// The value that was clicked; a second click corrects it.
    pub pinned: Option<MarkId>,
    pub editing: Option<Editing>,
    /// Shown whole above a text that has no room beside it.
    pub is_unfolded: bool,
}

impl CaseCard {
    /// The value whose words stand out in the text.
    pub fn active(&self) -> Option<MarkId> {
        self.hovered.or(self.pinned)
    }
}

/// The frame of every card in this column.
pub(super) fn frame(cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .relative()
        .pl(dp(8.))
        .rounded(RADIUS)
        .border_1()
        .border_color(palette.border_strong)
        .bg(palette.surface)
        .overflow_hidden()
        .type_body()
        .child(air_mail(RADIUS - px(1.), cx))
}

impl Reader {
    pub(super) fn case_card(&self, file: &CaseFile, lines: &[Line], cx: &mut Context<Self>) -> Div {
        let is_open = file.case.state == CaseState::NeedsMe;
        let content = div()
            .pt(dp(14.))
            .pb(dp(14.))
            .pr(dp(14.))
            .flex()
            .flex_col()
            .child(self.head(file, cx))
            .children(
                self.answered(&file.case.messages, cx)
                    .map(|line| line.pl(dp(INSET)).pt(dp(8.))),
            )
            .child(
                div()
                    .pl(dp(INSET))
                    .pt(dp(8.))
                    .flex()
                    .flex_col()
                    .children(self.rows(lines, cx)),
            )
            .children(self.editor(file, cx).map(|editor| editor.ml(dp(INSET))))
            .when(is_open, |this| {
                this.child(self.actions(file, cx).pl(dp(INSET)))
            });
        div()
            .flex()
            .flex_col()
            .child(frame(cx).child(content))
            .child(self.below(file, cx))
    }

    /// When the user wrote to them after their last mail.
    fn answered(&self, about: &[MessageKey], cx: &App) -> Option<Div> {
        let thread = &self.session.read(cx).mail.thread;
        let last = |is_own: bool| {
            let mails = thread.iter().filter(move |mail| mail.outgoing == is_own);
            mails.map(|mail| mail.sent_at).max()
        };
        let written = last(true).filter(|at| Some(*at) > last(false))?;
        let is_of_case = |message: &Message| about.contains(&message.key);
        thread.iter().any(is_of_case).then_some(())?;
        let line = div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(icon(IconName::Reply, dp(16.), Palette::of(cx).ink))
            .child(answered_words(written));
        Some(line)
    }

    /// How much time is left, or how the case ended.
    fn head(&self, file: &CaseFile, cx: &App) -> AnyElement {
        let case = &file.case;
        let day = |at| DateLabel::new(at).moment();
        if self.session.read(cx).is_answering() {
            return state_head(IconName::Send, "card.sending", t!("card.sending_note"), cx);
        }
        match (case.state, &file.wait) {
            (CaseState::Done, _) => {
                let (by, note) = match case.closed {
                    Some((at, ClosedBy::Them)) => ("card.closed_by_them", day(at)),
                    Some((at, ClosedBy::Invitation)) => ("card.meeting_over", day(at)),
                    _ => ("card.done", t!("card.done_note").into_owned()),
                };
                state_head(IconName::Check, by, note, cx)
            }
            (CaseState::Later, Some(wait)) if wait.content.until_answer => {
                let note = t!("card.waiting_note", date = day(wait.content.due));
                state_head(IconName::Hourglass, "card.waiting", note, cx)
            }
            (CaseState::Later, wait) => {
                let note = wait.as_ref().map_or_else(String::new, |wait| {
                    t!("card.later_note", date = day(wait.content.due)).into_owned()
                });
                state_head(IconName::Clock, "card.later", note, cx)
            }
            (CaseState::NeedsMe, _) => time_left(file, cx),
        }
    }

    /// What is known of earlier cases, and the way out of a wrong one.
    fn below(&self, file: &CaseFile, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let is_open = file.case.state == CaseState::NeedsMe;
        let mut open = self.session.read(cx).attention.board.needs_me.iter();
        let row = open.find(|row| row.id == file.case.id);
        div()
            .pt(dp(14.))
            .pl(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(10.))
            .type_body()
            .text_color(palette.muted)
            .children(row.map(|row| why_here(row, cx)))
            .children(earlier_row(file, cx))
            .when(is_open, |this| this.child(self.not_right(file, cx)))
    }
}

/// Column beside the text.
pub fn column_width(reader: Pixels, rem: Pixels) -> Pixels {
    let is_narrow = reader < dp(960.).to_pixels(rem);
    dp(if is_narrow { 340. } else { 396. }).to_pixels(rem)
}

fn state_head(symbol: IconName, title: &str, note: impl Into<String>, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    div()
        .pl(dp(INSET))
        .flex()
        .gap(dp(12.))
        .child(div().pt(dp(6.)).child(icon(symbol, dp(16.), palette.ink)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().type_title().child(t!(title).into_owned()))
                .child(div().text_color(palette.muted).child(note.into())),
        )
        .into_any_element()
}

/// How the time that is left is said, and until when.
fn time_words(file: &CaseFile) -> (String, String) {
    let now = Utc::now();
    let content = &file.case.content;
    let at = content.due.as_ref().and_then(|due| due.at);
    let is_counting = content.has_countdown;
    let (title, note) = match at {
        Some(at) => {
            let date = DateLabel::new(at).exact();
            let title = match (is_counting, at - now) {
                (_, left) if left <= TimeDelta::zero() => t!("card.too_late"),
                (false, _) => t!("card.stated"),
                (true, left) if left <= TimeDelta::hours(24) => t!("card.left"),
                (true, left) => t!("card.time_left", time = span(left)),
            };
            (title, t!("card.until_date", date = date).into_owned())
        }
        None if content.due.is_some() => (
            t!("card.date_unclear"),
            t!("card.date_unclear_note").into_owned(),
        ),
        None => (t!("card.no_date"), String::new()),
    };
    (title.into_owned(), note)
}

fn time_left(file: &CaseFile, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let now = Utc::now();
    let due = file.time_left(now);
    let is_counting = file.case.content.has_countdown;
    let (title, note) = time_words(file);
    let head = div()
        .flex()
        .items_center()
        .gap(dp(14.))
        .child(Pennant::new(due.urgency(), due.words(), PENNANT))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .when(!note.is_empty(), |this| {
                    this.child(div().text_color(palette.muted).child(note))
                }),
        );
    let line = file.time_line(now).filter(|_| is_counting);
    div()
        .child(head)
        .children(line.map(|line| line.show(cx).ml(dp(INSET)).mt(dp(12.))))
        .into_any_element()
}
