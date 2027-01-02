//! What both forms of a row are made of.

use gpui::{AnyElement, App, Div, FontWeight, SharedString, div, prelude::*};
use letter_attention::MailKind;
use letter_mail::MessageId;
use rust_i18n::t;

use super::{
    row::MessageRow,
    slots::{Fact, sender_mark},
};
use crate::{
    accounts::account_stamp,
    at_hand::AtHandButton,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{IconName, TypeScale, Working, dp, icon, placeholder_bar},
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
    /// Every row shows its box, because one is ticked.
    pub has_boxes: bool,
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

    /// When a message of the list came. The order of the list says the same.
    pub fn time(self, id: MessageId) -> String {
        let Some(moment) = id.listed_at() else {
            return String::new();
        };
        let date = DateLabel::new(moment);
        if self.is_under_day {
            date.time()
        } else {
            date.short()
        }
    }
}

pub(super) struct Parts {
    pub mark: AnyElement,
    pub sender: Div,
    pub subject: Div,
    pub preview: Div,
    pub fact: Option<AnyElement>,
    /// The fact is the time that is left, which stays in sight under the
    /// pointer.
    pub is_waiting: bool,
    /// The code or the link of the mail, which can be taken from here.
    pub at_hand: Option<AtHandButton>,
    /// Paperclip, star and stamp.
    pub marks: Div,
    pub time: Div,
}

impl MessageRow {
    pub(super) fn subject(&self) -> SharedString {
        if self.message.subject.is_empty() {
            t!("mail.no_subject").into_owned().into()
        } else {
            self.message.subject.clone().into()
        }
    }

    /// The other side: own mail is known by whom it went to.
    pub(super) fn name(&self) -> String {
        match self.facts.to.as_deref() {
            Some("") => t!("list.to_nobody").into_owned(),
            Some(names) => t!("list.to", names = names).into_owned(),
            None => self.message.from.display_name().to_owned(),
        }
    }

    pub(super) fn parts(&self, fact: Option<Fact>, cx: &App) -> Parts {
        let palette = Palette::of(cx);
        let message = &self.message;
        let name = self.name();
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
            mark: match &self.facts.to {
                Some(_) => self.own_mark(palette, cx),
                None => {
                    let is_unclear =
                        matches!(fact, Some(Fact::Check | Fact::Spam | Fact::SetAside));
                    sender_mark(&name, &self.facts, is_unclear, cx)
                }
            },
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
            at_hand: self.facts.at_hand.as_ref().and_then(|offer| {
                let id = ("at-hand", message.id.0 as u64);
                AtHandButton::new(id, offer, &self.session)
            }),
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
                .child(self.style.time(message.id)),
        }
    }
}

/// A row whose message is still being read. Its place and its time are known.
pub(super) fn blank_row(id: MessageId, style: RowStyle, cx: &App) -> AnyElement {
    let time = div()
        .flex_none()
        .text_color(Palette::of(cx).muted)
        .child(style.time(id));
    bare_row(style, cx).child(time).into_any_element()
}

/// Enough for the highest window; what does not fit is cut.
const PLACES_HEIGHT: f32 = 2160.;

/// Where the rows of a list will stand that is on its way.
pub(super) fn placeholder_rows(style: RowStyle, cx: &App) -> Div {
    let words = t!("groups.reading_mails").into_owned();
    let head = div()
        .h(dp(style.height()))
        .flex()
        .flex_none()
        .items_center()
        .pl(dp(if style.is_wide { 24. } else { 28. }))
        .child(Working::new("list-loading", words));
    div()
        .debug_selector(|| "placeholders".into())
        .size_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(head)
        .children(
            (0..(PLACES_HEIGHT / style.height()) as usize).map(|_| bare_row(style, cx).flex_none()),
        )
}

/// A row without its words.
fn bare_row(style: RowStyle, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .w_full()
        .h(dp(style.height()))
        .pl(dp(if style.is_wide { 98. } else { 28. }))
        .pr(dp(if style.is_wide { 24. } else { 12. }))
        .flex()
        .items_center()
        .gap(dp(14.))
        .type_body()
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .w(dp(162.))
                .flex_none()
                .child(placeholder_bar(dp(110.), cx)),
        )
        .child(div().flex_1().child(placeholder_bar(dp(260.), cx)))
}

impl MessageRow {
    /// Own mail stands beside a sheet of paper on its way. A draft that is
    /// fetched to be written on says so there.
    fn own_mark(&self, palette: Palette, cx: &App) -> AnyElement {
        let sheet = icon(IconName::Send, dp(16.), palette.muted);
        let is_fetched = self.session.read(cx).writing.adopting == Some(self.message.id);
        let sign = match is_fetched {
            true => Working::new("adopting", t!("letter.loading"))
                .silent_words()
                .of_a_server()
                .in_place_of(true, sheet)
                .into_any_element(),
            false => sheet.into_any_element(),
        };
        div()
            .size(dp(22.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(sign)
            .into_any_element()
    }
}
