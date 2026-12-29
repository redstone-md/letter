//! Below every page: how far the servers are with a large job, and what holds
//! small ones up. It moves only when a server answers.

use gpui::{AnyElement, App, Div, Entity, div, prelude::*, relative};
use letter_accounts::AccountId;
use letter_mail::MailChange;
use rust_i18n::t;

use super::{
    running::{Running, can_take_back, share},
    words::{change_name, progress_words},
};
use crate::{
    app::dispatch::{Halt, RunningJob},
    journal::JOURNAL,
    session::{Page, Session},
    shared::{
        palette::Palette,
        phrase::colon,
        plural::plural,
        ui::{Button, IconName, TypeScale, dp, icon},
    },
};

/// More of them stand in the journal.
const SHOWN: usize = 2;

pub fn progress_line(session: &Entity<Session>, cx: &App) -> Option<AnyElement> {
    let state = session.read(cx);
    let running = state.area::<Running>()?;
    let jobs: Vec<_> = running
        .large()
        .take(SHOWN)
        .enumerate()
        .map(|(index, job)| of_job(index, job, running.halt_of(job), session, cx))
        .collect();
    let hidden = running.large().count().saturating_sub(SHOWN);
    let held = running.held_up().map(|(count, account, halt)| {
        let words = plural("bulk.held", count as u64);
        line(IconName::Clock, cx).child(
            div()
                .flex_1()
                .min_w_0()
                .child(format!("{words}. {}", halt_words(state, account, halt))),
        )
    });
    if jobs.is_empty() && held.is_none() {
        return None;
    }
    let palette = Palette::of(cx);
    Some(
        div()
            .id("progress")
            .role(gpui::Role::Status)
            .flex_none()
            .px(dp(12.))
            .py(dp(4.))
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(palette.border)
            .type_body()
            .children(jobs)
            .children((hidden > 0).then(|| {
                let session = session.clone();
                let more = plural("bulk.more_jobs", hidden as u64);
                div()
                    .flex()
                    .child(Button::new("more-jobs", more).small().quiet().on_click(
                        move |_, _, cx| {
                            session.update(cx, |it, cx| it.go_to(Page::Area(JOURNAL), cx));
                        },
                    ))
            }))
            .children(held)
            .into_any_element(),
    )
}

fn of_job(
    index: usize,
    running: &RunningJob,
    halt: Option<(&AccountId, Halt)>,
    session: &Entity<Session>,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let job = &running.job;
    let name = if job.undo_of.is_some() {
        t!(
            "bulk.job.undo",
            name = change_name(&job.change, &state.mail.folders)
        )
        .into_owned()
    } else {
        change_name(&job.change, &state.mail.folders)
    };
    let progress = progress_words(&job.tally);
    let note = if job.is_paused {
        Some(t!("bulk.paused").into_owned())
    } else {
        halt.map(|(account, halt)| halt_words(state, account, halt))
    };
    let (id, is_paused) = (job.id, job.is_paused);
    let pausing = session.clone();
    let label = if is_paused {
        t!("bulk.go_on")
    } else {
        t!("bulk.pause")
    };
    let pause = Button::new(("pause", index), label.into_owned())
        .small()
        .on_click(move |_, _, cx| {
            pausing.update(cx, |session, cx| session.pause_job(id, !is_paused, cx));
        });
    let again = (halt.is_some() && !is_paused).then(|| {
        let session = session.clone();
        Button::new(("again", index), t!("bulk.try_now"))
            .small()
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.pause_job(id, false, cx));
            })
    });
    let is_deletion = job.change == MailChange::Delete;
    let undo = can_take_back(running).then(|| {
        let session = session.clone();
        Button::new(("take-back", index), t!("act.undo"))
            .small()
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| {
                    if is_deletion {
                        session.stop_deletion(id, cx);
                    } else {
                        session.take_back_jobs(vec![id], cx);
                    }
                });
            })
    });
    let symbol = if is_paused || halt.is_some() {
        IconName::Clock
    } else {
        IconName::Refresh
    };
    line(symbol, cx)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(dp(12.))
                .child(div().child(colon(&name, &progress)))
                .child(bar(share(running), palette))
                .children(note.map(|note| div().text_color(palette.muted).child(note))),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .gap(dp(6.))
                .children(again)
                .child(pause)
                .children(undo),
        )
}

fn line(symbol: IconName, cx: &App) -> Div {
    div()
        .min_h(dp(36.))
        .pl(dp(12.))
        .pr(dp(4.))
        .py(dp(4.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .child(icon(symbol, dp(16.), Palette::of(cx).muted))
}

fn bar(share: f32, palette: Palette) -> Div {
    div()
        .w(dp(120.))
        .h(dp(4.))
        .flex_none()
        .rounded_full()
        .bg(palette.border)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded_full()
                .bg(palette.accent),
        )
}

fn halt_words(session: &Session, account: &AccountId, halt: Halt) -> String {
    let name = session.account(account);
    let name = name.map_or_else(|| account.as_str(), |account| account.address.as_str());
    let key = match halt {
        Halt::NoAnswer => "bulk.halt.no_answer",
        Halt::SignIn => "bulk.halt.sign_in",
    };
    t!(key, account = name).into_owned()
}
