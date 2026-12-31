//! Nothing that happens by itself moves what somebody looks at.

use chrono::{TimeDelta, Utc};
use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size};
use letter_attention::CaseId;
use letter_mail::{AccountState, FailureKind};

use super::{open, settle, settle_board};
use crate::session::{
    Page, Session,
    attention_state::{Board, CaseRow, DueTime},
};

/// Where rows stand on the screen.
pub(crate) struct Places(Vec<(&'static str, Bounds<Pixels>)>);

impl Places {
    pub(crate) fn of(cx: &mut VisualTestContext, rows: impl IntoIterator<Item = String>) -> Self {
        cx.run_until_parked();
        // GPUI asks for names that live as long as the program.
        let rows = rows.into_iter().map(|row| &*row.leak());
        let places: Vec<_> = rows
            .filter_map(|row| Some((row, cx.debug_bounds(row)?)))
            .collect();
        assert!(places.len() > 1, "too few rows on the screen");
        Self(places)
    }

    /// Fails when `event` moved one of them.
    pub(crate) fn stand_after(&self, event: &str, cx: &mut VisualTestContext) {
        cx.run_until_parked();
        for (row, before) in &self.0 {
            assert_eq!(cx.debug_bounds(row), Some(*before), "{row} after {event}");
        }
    }
}

pub(crate) fn case_names(session: &Entity<Session>, cx: &mut VisualTestContext) -> Vec<String> {
    session.read_with(cx, |session, _| {
        let cases = session.attention.laid.needs_me.iter();
        cases.map(|case| format!("case {}", case.id.0)).collect()
    })
}

fn change_board(
    session: &Entity<Session>,
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut Board),
) {
    session.update(cx, |session, cx| {
        let mut board = (*session.attention.board).clone();
        change(&mut board);
        session.take_board(board, false);
        cx.notify();
    });
}

/// The user saw the table go up and down while nobody touched it.
#[gpui::test]
fn the_cases_stand_still_whatever_happens(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    settle_board(&session, cx);
    for width in [1400., 900.] {
        cx.simulate_resize(size(px(width), px(900.)));
        session.update(cx, Session::lay_rows);
        let names = case_names(&session, cx);
        let places = Places::of(cx, names);
        let new = CaseId(900_000 + width as i64);

        change_board(&session, cx, |board| {
            let case = CaseRow {
                due: DueTime::At {
                    at: Utc::now() + TimeDelta::hours(1),
                    is_uncertain: false,
                },
                ..CaseRow::sample(new.0)
            };
            board.needs_me.insert(0, case);
        });
        places.stand_after("a new case", cx);

        let accounts = session.read_with(cx, |session, _| {
            let accounts = session.accounts.iter().map(|it| it.id.clone());
            accounts.collect::<Vec<_>>()
        });
        session.update(cx, |session, cx| {
            session.health.syncing.extend(accounts.clone());
            cx.notify();
        });
        places.stand_after("the beginning of a check", cx);
        session.update(cx, |session, cx| {
            session.health.syncing.clear();
            cx.notify();
        });
        places.stand_after("its end", cx);

        let before = session.read_with(cx, |session, _| session.health.mailboxes.clone());
        for reason in [FailureKind::Offline, FailureKind::PasswordRefused] {
            session.update(cx, |session, cx| {
                for mailbox in session.health.mailboxes.values_mut() {
                    mailbox.state = AccountState::NotRead {
                        since: None,
                        reason,
                    };
                }
                cx.notify();
            });
            places.stand_after("a fault", cx);
        }
        session.update(cx, |session, cx| {
            session.health.mailboxes = before;
            cx.notify();
        });
        places.stand_after("the end of all faults", cx);

        change_board(&session, cx, |board| {
            board.needs_me.remove(1);
        });
        places.stand_after("a case that was settled elsewhere", cx);

        let button = cx.debug_bounds("show-new").expect("a button");
        cx.simulate_click(button.center(), Modifiers::default());
        cx.run_until_parked();
        session.read_with(cx, |session, _| {
            assert_eq!(session.attention.laid.needs_me[0].id, new);
            assert_eq!(session.unshown(), 0);
        });
    }
}

#[gpui::test]
fn new_mail_waits_above_a_list_that_is_read(cx: &mut TestAppContext) {
    let (session, cx) = open(cx);
    cx.simulate_resize(size(px(1400.), px(900.)));
    session.update(cx, |session, cx| session.go_to(Page::Mail, cx));
    settle(&session, cx);
    let all = session.update(cx, |session, cx| {
        let all = session.mail.rows.order().shown().clone();
        // As the list was before the first and the third of them came.
        let new = [all[0], all[2]];
        session.mail.rows.leave_out(|id| new.contains(&id));
        cx.notify();
        all
    });
    let names = all.iter().map(|id| format!("mail {}", id.0));
    let places = Places::of(cx, names);

    session.update(cx, |session, cx| session.reload_by_itself(cx));
    settle(&session, cx);
    places.stand_after("two new mails", cx);
    session.update(cx, |session, cx| {
        assert_eq!(session.unlisted(), 2);
        session.list_new(cx);
    });
    settle(&session, cx);
    session.read_with(cx, |session, _| {
        assert_eq!(session.mail.rows.order().shown(), &all);
        assert_eq!(session.unlisted(), 0);
    });
}
