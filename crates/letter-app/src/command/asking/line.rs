//! What the servers said to a search, in words.

use gpui::{App, Div, Entity, SharedString, div, prelude::*};
use rust_i18n::t;

use super::{Press, Reply};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{Button, IconName, ProgressBar, TypeScale, Working, dp},
    },
};

/// Accounts that failed and are named; the others are counted.
const NAMED: usize = 2;

pub fn button_label(press: Press) -> String {
    match press {
        Press::First => t!("command.server.ask"),
        Press::Again => t!("command.server.ask_again"),
        Press::More => t!("command.server.ask_more"),
    }
    .into_owned()
}

/// `None` until they were asked.
pub fn server_words(session: &Session, text: &str) -> Option<String> {
    let answers = session.answers(text);
    if answers.is_empty() {
        return None;
    }
    let is_nothing = |reply: &Reply| matches!(reply, Reply::NothingToAsk);
    if answers.iter().all(|it| is_nothing(&it.reply)) {
        return Some(t!("command.server.nothing_to_ask").into_owned());
    }
    let is_waiting = answers.iter().any(|it| matches!(it.reply, Reply::Waiting));
    let found = answers.iter().filter_map(|it| match &it.reply {
        Reply::Found(answer) => Some((&it.account, answer)),
        _ => None,
    });
    let found: Vec<_> = found.collect();
    let (count, total) = (found.len(), answers.len());
    let mut words = vec![if is_waiting {
        t!("command.server.asking", count = count, total = total).into_owned()
    } else {
        t!("command.server.answered", count = count, total = total).into_owned()
    }];
    let new = found.iter().map(|(_, it)| it.new.len()).sum::<usize>();
    let arriving = found.iter().map(|(_, it)| it.arriving).sum::<usize>();
    for (key, count) in [
        ("command.server.new", new),
        ("command.server.arriving", arriving),
    ] {
        if count > 0 {
            words.push(plural(key, count as u64));
        }
    }
    if found.iter().any(|(_, answer)| answer.has_more) {
        words.push(t!("command.server.has_more").into_owned());
    }
    let is_partial = found.iter().any(|(_, answer)| {
        answer.has_more || answer.failure.is_some() || !answer.folders_left_out.is_empty()
    });
    if count == total && !is_partial && new + arriving == 0 {
        words.push(t!("command.server.nothing_more").into_owned());
    }
    let mut failures: Vec<_> = answers
        .iter()
        .filter_map(|it| match &it.reply {
            Reply::Failed(words) => Some(format!("{}.", words.trim_end_matches('.'))),
            _ => None,
        })
        .collect();
    failures.extend(
        found
            .iter()
            .filter(|(_, answer)| answer.failure.is_some() || !answer.folders_left_out.is_empty())
            .map(|(id, _)| {
                t!("command.server.in_part", account = session.address_of(id)).into_owned()
            }),
    );
    let others = failures.len().saturating_sub(NAMED);
    words.extend(failures.into_iter().take(NAMED));
    if others > 0 {
        words.push(t!("command.server.others_failed", count = others).into_owned());
    }
    Some(words.join(" "))
}

/// How many servers have answered, while others have not, and that Letter still
/// waits for them. The words beside it say the same.
pub fn asking_sign(session: &Session, text: &str) -> Option<Div> {
    let answers = session.answers(text);
    if !answers.iter().any(|it| matches!(it.reply, Reply::Waiting)) {
        return None;
    }
    let found = answers.iter();
    let found = found.filter(|it| matches!(it.reply, Reply::Found(_)));
    let (count, total) = (found.count() as u64, answers.len() as u64);
    let words = t!("command.server.asking", count = count, total = total);
    let id = |part| SharedString::from(format!("asking {part} {text}"));
    let bar = ProgressBar::new(id("bar"), words.clone(), count, total).width(dp(120.));
    let mark = Working::new(id("mark"), words).silent_words();
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .child(mark.patient().of_a_server())
            .child(bar),
    )
}

/// Below the words of a search in the list of Mail.
pub fn server_line(session: &Entity<Session>, cx: &App) -> Option<Div> {
    let state = session.read(cx);
    let text = state.mail.query.clone();
    let words = server_words(state, &text);
    let sign = asking_sign(state, &text);
    let press = state.server_press(&text);
    if words.is_none() && press.is_none() {
        return None;
    }
    let session = session.clone();
    let button = press.map(|press| {
        Button::new("ask-servers", button_label(press))
            .icon(IconName::Infrastructure)
            .small()
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.ask_servers(&text, cx));
            })
    });
    Some(
        div()
            // As high with the words as with the button, so the list stands.
            .min_h(dp(36.))
            .pb(dp(8.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(8.))
            .type_note()
            .text_color(Palette::of(cx).muted)
            .children(words.map(|words| div().min_w_0().child(words)))
            .children(sign)
            .children(button),
    )
}
