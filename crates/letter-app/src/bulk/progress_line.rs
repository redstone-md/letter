//! Below every page: how far the servers are with a large job, and what holds
//! small ones up. It moves only when a server answers.

use gpui::{AnyElement, App, Div, Entity, div, prelude::*};
use letter_accounts::AccountId;
use letter_mail::{JobId, MailChange};
use rust_i18n::t;

use super::{
    running::{Running, can_take_back},
    words::{answered, job_name, progress_words},
};
use crate::{
    app::dispatch::{Halt, RunningJob},
    journal::JOURNAL,
    session::{Page, Session},
    shared::{
        palette::Palette,
        phrase::colon,
        plural::plural,
        ui::{Button, IconName, ProgressBar, TypeScale, Working, dp, icon},
    },
};

/// More of them stand in the journal.
const SHOWN: usize = 2;

pub fn progress_line(session: &Entity<Session>, cx: &App) -> Option<AnyElement> {
    let state = session.read(cx);
    let none = Running::default();
    let running = state.area::<Running>().unwrap_or(&none);
    let accepted = state.is_accepting().then(|| {
        let sign = Working::new("bulk-accepted", t!("bulk.looking"));
        bare_line().child(sign)
    });
    let jobs: Vec<_> = running
        .large()
        .take(SHOWN)
        .enumerate()
        .map(|(index, job)| of_job(index, job, running, session, cx))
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
    if jobs.is_empty() && held.is_none() && accepted.is_none() {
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
            .children(accepted)
            .children(held)
            .into_any_element(),
    )
}

fn of_job(
    index: usize,
    running: &RunningJob,
    jobs: &Running,
    session: &Entity<Session>,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let job = &running.job;
    let name = job_name(job, &state.mail.folders);
    let progress = progress_words(&job.tally);
    let note = hindrance(state, jobs, running);
    let is_halted = jobs.halt_of(running).is_some();
    let (id, is_paused) = (job.id, job.is_paused);
    let pause = pause_button(session, id, !is_paused);
    let again = (is_halted && !is_paused).then(|| again_button(session, id));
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
    let symbol = if is_paused || is_halted {
        IconName::Clock
    } else {
        // It stands still: the bar moves.
        IconName::Postmark
    };
    let (done, total) = (answered(&job.tally).into(), job.tally.total.into());
    let bar = ProgressBar::new(("job-bar", id.0 as u64), name.clone(), done, total).width(dp(120.));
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
                .child(bar)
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
    bare_line().child(icon(symbol, dp(16.), Palette::of(cx).muted))
}

fn bare_line() -> Div {
    div()
        .min_h(dp(36.))
        .pl(dp(12.))
        .pr(dp(4.))
        .py(dp(4.))
        .flex()
        .items_center()
        .gap(dp(8.))
}

/// Why a job does not go on.
pub fn hindrance(session: &Session, running: &Running, job: &RunningJob) -> Option<String> {
    if job.job.is_paused {
        return Some(t!("bulk.paused").into_owned());
    }
    let (account, halt) = running.halt_of(job)?;
    Some(halt_words(session, account, halt))
}

/// Lets a job go on that was stopped, or stops it.
pub fn pause_button(session: &Entity<Session>, job: JobId, goes_on: bool) -> Button {
    let label = if goes_on {
        t!("bulk.pause")
    } else {
        t!("bulk.go_on")
    };
    let session = session.clone();
    Button::new(("pause", job.0 as u64), label.into_owned())
        .small()
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.pause_job(job, goes_on, cx));
        })
}

/// Asks the server again that a job waits for.
pub fn again_button(session: &Entity<Session>, job: JobId) -> Button {
    let session = session.clone();
    Button::new(("again", job.0 as u64), t!("bulk.try_now"))
        .small()
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.pause_job(job, false, cx));
        })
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
