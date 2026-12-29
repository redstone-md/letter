//! The lower lines of Now: people, what was put away, what went aside.

use gpui::{AnyElement, App, Context, Div, Entity, FontWeight, SharedString, div, prelude::*};
use letter_core::Place;
use letter_mail::MessageId;
use letter_settings::MailMode;
use rust_i18n::t;

use super::{links::TextLink, now_lines::since_yesterday, times::back_words};
use crate::{
    session::{
        Page, Session,
        attention_state::{LaterRow, PersonRow},
    },
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{TypeScale, dp},
    },
};

/// Names that fit into one line.
const NAMES: usize = 3;

/// A heading with what it counts and the way there.
pub fn section_line(title: String, count: Option<u64>, cx: &App) -> Div {
    div()
        .w_full()
        .min_h(dp(40.))
        .px(dp(24.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .type_body()
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(count.map(|count| {
            div()
                .flex_none()
                .text_color(Palette::of(cx).muted)
                .child(grouped(count))
        }))
}

/// The first line of a new section stands apart from the rows above it.
pub fn below(line: Div) -> Div {
    div().w_full().pt(dp(12.)).child(line)
}

fn go(
    session: &Entity<Session>,
    id: &'static str,
    keys: Option<&'static str>,
    go: impl Fn(&mut Session, &mut Context<Session>) + 'static,
) -> AnyElement {
    let session = session.clone();
    let link = TextLink::new(id, t!("act.open"), move |_, _, cx| {
        session.update(cx, |session, cx| go(session, cx));
    });
    match keys {
        Some(keys) => link.keys(keys),
        None => link,
    }
    .into_any_element()
}

/// "From people  3 new: Petr N., J. Novak, O. Bondar · 1 read, not answered".
pub fn people_line(session: &Entity<Session>, cx: &App) -> Div {
    let people = &session.read(cx).attention.board.people;
    let muted = Palette::of(cx).muted;
    let mut parts = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(dp(16.))
        .overflow_hidden()
        .text_color(muted);
    if people.new.is_empty() && people.not_answered.is_empty() {
        parts = parts.child(t!("now.people_none").into_owned());
    }
    for (key, rows) in [
        ("now.people_new", &people.new),
        ("now.people_left", &people.not_answered),
    ] {
        if !rows.is_empty() {
            parts = parts.child(names(session, key, rows));
        }
    }
    section_line(t!("now.people").into_owned(), None, cx)
        .child(parts)
        .child(go(session, "open-people", Some("G P"), |session, cx| {
            session.set_mode(MailMode::Messenger, cx);
        }))
}

fn names(session: &Entity<Session>, key: &str, rows: &[PersonRow]) -> Div {
    let rest = rows.len().saturating_sub(NAMES);
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(dp(12.))
        .child(
            div()
                .flex_none()
                .child(plural(key, rows.iter().map(|row| row.mails).sum())),
        )
        .children(rows.iter().take(NAMES).map(|row| name(session, row)))
        .when(rest > 0, |this| {
            this.child(
                div()
                    .flex_none()
                    .child(t!("now.and_more", count = grouped(rest as u64)).into_owned()),
            )
        })
}

fn name(session: &Entity<Session>, row: &PersonRow) -> TextLink {
    let (session, id): (_, MessageId) = (session.clone(), row.id);
    let element = SharedString::from(format!("person {}", id.0));
    let words = if row.mails > 1 {
        format!("{}, {}", row.who, plural("list.of_mail", row.mails))
    } else {
        row.who.clone()
    };
    TextLink::new(element, words, move |_, _, cx| {
        session.update(cx, |session, cx| session.open_message(id, cx));
    })
}

/// "Later  9  one due today: Registrar, transfer code".
pub fn later_line(session: &Entity<Session>, cx: &App) -> Div {
    let later = &session.read(cx).attention.board.later;
    let text = later_words(later);
    let line = section_line(t!("place.later").into_owned(), Some(later.len() as u64), cx);
    let line = line.child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(Palette::of(cx).muted)
            .child(text),
    );
    line.child(go(session, "open-later", Some("G L"), |session, cx| {
        session.show(Page::Later, cx);
    }))
}

fn later_words(later: &[LaterRow]) -> String {
    let Some(first) = later.first() else {
        return t!("now.later_none").into_owned();
    };
    let today = later.iter().filter(|row| row.is_due_today).count() as u64;
    let lead = if today > 0 {
        plural("now.later_today", today)
    } else {
        t!("now.later_next", date = back_words(first.until)).into_owned()
    };
    let what = [first.who.as_str(), first.title.as_str()];
    let what: Vec<_> = what.into_iter().filter(|part| !part.is_empty()).collect();
    format!("{lead} {}", what.join(", "))
}

/// "Quiet  163 since yesterday 18:00".
pub fn aside_line(session: &Entity<Session>, place: Place, cx: &App) -> Div {
    let state = session.read(cx);
    let (title, id) = match place {
        Place::Quiet => (t!("place.quiet"), "open-quiet"),
        _ => (t!("place.spam"), "open-spam"),
    };
    let since = DateLabel::new(state.attention.board.day.since).time();
    let count = grouped(since_yesterday(state, place));
    section_line(title.into_owned(), None, cx)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(Palette::of(cx).muted)
                .child(t!("now.since", count = count, time = since).into_owned()),
        )
        .children((place == Place::Quiet).then(|| {
            let open = |session: &mut Session, cx: &mut Context<Session>| {
                session.show_groups(None, cx);
            };
            let session = session.clone();
            TextLink::new("open-groups", t!("groups.link"), move |_, _, cx| {
                session.update(cx, open);
            })
            .keys("G Q")
        }))
        .child(go(session, id, None, move |session, cx| {
            session.open_place(place, cx);
        }))
}
