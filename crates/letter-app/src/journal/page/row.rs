//! The lines of the list. All have one height.

use gpui::{AnyElement, App, Div, Entity, FontWeight, SharedString, Stateful, div, prelude::*};
use rust_i18n::t;

use super::mail_row::mail;
use crate::{
    accounts::account_stamp,
    journal::entry::{By, Entry, Fate, Inside, Journal, Line},
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, IconName, Tooltip, TypeScale, dp, icon, inner_ring},
    },
};

const HEIGHT: f32 = 38.;
/// Stamps beside an entry; an act on more mailboxes says so in its plan.
const STAMPS: usize = 3;

pub(super) fn line(
    session: &Entity<Session>,
    journal: &Journal,
    index: usize,
    line: &Line,
    cx: &App,
) -> AnyElement {
    match line {
        Line::Section(by, count) => section(*by, count, cx),
        Line::Entry(at) => entry(session, index, &journal.entries[*at], cx),
        Line::Inside(_, at) => {
            let row = session.read(cx).journal().and_then(|state| state.row(*at));
            match row {
                Some(row) => mail(session, index, row, cx),
                None => note("", cx),
            }
        }
        Line::Note(words) => note(words, cx),
    }
}

fn section(by: By, count: &str, cx: &App) -> AnyElement {
    let name = match by {
        By::You => t!("journal.by.you"),
        By::Letter => t!("journal.by.letter"),
        By::Programs => t!("journal.by.programs"),
    };
    div()
        .w_full()
        .h(dp(HEIGHT))
        .px(dp(12.))
        .pb(dp(6.))
        .flex()
        .items_end()
        .gap(dp(8.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name.into_owned()),
        )
        .child(
            div()
                .text_color(Palette::of(cx).muted)
                .child(count.to_owned()),
        )
        .into_any_element()
}

pub(super) fn frame(id: (&'static str, usize), cx: &App) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .h(dp(HEIGHT))
        .px(dp(12.))
        .flex()
        .items_center()
        .gap(dp(12.))
        .border_t_1()
        .border_color(Palette::of(cx).border)
}

fn entry(session: &Entity<Session>, index: usize, entry: &Entry, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let journal = state.journal();
    let is_current = journal.is_some_and(|it| it.cursor.as_ref() == Some(&entry.name));
    let is_open = journal.is_some_and(|it| it.opened.as_ref() == Some(&entry.name));
    let can_open = entry.inside != Inside::Nothing;
    let date = DateLabel::new(entry.at);
    let when = if entry.is_day {
        DateLabel::whole_day(date.date())
    } else {
        date.short()
    };
    let words = [&when, &entry.title, &entry.count, &entry.detail];
    let label: SharedString = words.map(String::as_str).join(", ").into();
    let stamps = entry.accounts.iter().take(STAMPS);
    let stamps = stamps.filter_map(|id| account_stamp(state, id, 22.));
    let symbol = if is_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let is_taken_back = entry.fate == Fate::TakenBack;
    let opening = session.clone();
    let name = entry.name.clone();
    frame(("entry", index), cx)
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(is_current)
        .when(is_current, |this| this.bg(palette.selected))
        .when(!is_current && can_open, |this| {
            this.hover(|style| style.bg(palette.hover))
        })
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
        .on_click(move |_, _, cx| {
            opening.update(cx, |session, cx| session.toggle_journal_entry(&name, cx));
        })
        .child(
            div()
                .w(dp(16.))
                .flex_none()
                .children(can_open.then(|| icon(symbol, dp(16.), palette.muted))),
        )
        .child(
            div()
                .w(dp(64.))
                .flex_none()
                .truncate()
                .type_note()
                .text_color(palette.muted)
                .child(when),
        )
        .child(
            div()
                .flex_none()
                .max_w(dp(280.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .when(is_taken_back, |this| {
                    this.text_color(palette.muted).line_through()
                })
                .child(entry.title.clone()),
        )
        .child(
            div()
                .flex_none()
                .max_w(dp(440.))
                .truncate()
                .when(entry.has_trouble, |this| this.text_color(palette.signal))
                .child(entry.count.clone()),
        )
        .child(
            div()
                .id("detail")
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(palette.muted)
                .when(entry.detail.len() > 60, |this| {
                    this.tooltip(Tooltip::of(entry.detail.clone(), None))
                })
                .child(entry.detail.clone()),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .gap(dp(4.))
                .items_center()
                .children(stamps)
                .when(entry.accounts.len() > STAMPS, |this| {
                    let more = format!("+{}", entry.accounts.len() - STAMPS);
                    this.child(div().type_note().text_color(palette.muted).child(more))
                }),
        )
        .children(fate(session, index, entry, cx))
        .into_any_element()
}

/// The way back, or why there is none.
fn fate(session: &Entity<Session>, index: usize, entry: &Entry, cx: &App) -> Option<AnyElement> {
    let words = match &entry.fate {
        Fate::Open(_, until) => {
            let (session, name) = (session.clone(), entry.name.clone());
            let tip = until.map(|until| {
                let until = DateLabel::new(until).day();
                Tooltip::of(t!("journal.until", date = until).into_owned(), None)
            });
            return Some(
                div()
                    .id("undo")
                    .flex_none()
                    .when_some(tip, |this, tip| this.tooltip(tip))
                    .child(
                        Button::new(("undo", index), t!("act.undo"))
                            .small()
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                session.update(cx, |session, cx| {
                                    session.take_back_entry(&name, cx);
                                });
                            }),
                    )
                    .into_any_element(),
            );
        }
        Fate::Settled => return None,
        Fate::TakenBack => t!("journal.taken_back"),
        Fate::Final => t!("journal.final"),
        Fate::Expired => t!("journal.expired"),
    };
    Some(
        div()
            .flex_none()
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(words.into_owned())
            .into_any_element(),
    )
}

fn note(words: &str, cx: &App) -> AnyElement {
    frame(("note", 0), cx)
        .pl(dp(116.))
        .type_note()
        .text_color(Palette::of(cx).muted)
        .child(words.to_owned())
        .into_any_element()
}
