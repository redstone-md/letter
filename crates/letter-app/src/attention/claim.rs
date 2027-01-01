//! What may honestly be said while no case is open (section 7.1).

use chrono::{DateTime, Local, Utc};
use gpui::{App, Div, Entity, div, prelude::*};
use letter_accounts::AccountId;
use letter_language::sentence;
use rust_i18n::t;

use super::envelope::closed_envelope;
use crate::{
    accounts::summary,
    session::{Page, Session, attention::Claim},
    shared::{
        dates::DateLabel,
        due::span,
        palette::Palette,
        plural::{grouped, plural, plural_with},
        ui::{Button, TypeScale, Working, dp},
    },
};

/// The sentence, and what it rests on.
struct Words {
    title: String,
    detail: String,
}

/// The place of the cases when there are none.
pub fn claim_block(session: &Entity<Session>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let claim = state.claim();
    let unshown = state.unshown();
    let has_cases = !state.attention.board.needs_me.is_empty();
    let way = way_out(session, claim.as_ref());
    let is_loading = claim.is_none() && !state.attention.is_unreadable && !has_cases;
    let words = match claim {
        // They came while the page said that there are none.
        None if has_cases && unshown > 0 => Words {
            title: plural("now.title", state.waiting_cases().unwrap_or_default()),
            detail: String::new(),
        },
        Some(claim) => words(claim, state),
        None if state.attention.is_unreadable => Words {
            title: t!("claim.unreadable").into_owned(),
            detail: String::new(),
        },
        None => Words {
            title: t!("claim.loading").into_owned(),
            detail: String::new(),
        },
    };
    div()
        .px(dp(24.))
        .pt(dp(16.))
        .pb(dp(28.))
        // As high as two lines of explanation and a button, whatever is said.
        .min_h(dp(172.))
        .flex()
        .items_center()
        .gap(dp(36.))
        .child(closed_envelope(cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .max_w(dp(680.))
                .whitespace_normal()
                .child(
                    div()
                        .type_heading()
                        .flex()
                        .items_center()
                        .gap(dp(12.))
                        .child(div().min_w_0().child(words.title))
                        .children(is_loading.then(|| {
                            let sign = Working::new("claim-loading", t!("claim.loading"));
                            sign.silent_words().patient()
                        })),
                )
                .when(!words.detail.is_empty(), |this| {
                    this.child(
                        div()
                            .pt(dp(4.))
                            .type_body()
                            .text_color(palette.muted)
                            .child(words.detail),
                    )
                })
                .children(way.map(|way| div().pt(dp(12.)).flex().child(way))),
        )
}

/// What helps, where something does.
fn way_out(session: &Entity<Session>, claim: Option<&Claim>) -> Option<Button> {
    let (page, label) = match claim? {
        Claim::NoMailbox => (Page::AddAccount, t!("claim.add_mailbox")),
        Claim::NotRead { .. } => (Page::Accounts, t!("claim.open_accounts")),
        Claim::NothingCertain { .. } => (Page::Unclear, t!("act.sort_out")),
        _ => return None,
    };
    let session = session.clone();
    let button = Button::new("way-out", label).on_click(move |_, _, cx| {
        session.update(cx, |session, cx| session.show(page, cx));
    });
    Some(if page == Page::AddAccount {
        button.primary()
    } else {
        button
    })
}

fn words(claim: Claim, session: &Session) -> Words {
    match claim {
        Claim::BalanceOff { count } => Words {
            title: format!("{}.", plural("now.no_place", count)),
            detail: summary(session),
        },
        Claim::Unexamined {
            count,
            is_disk_full,
        } => Words {
            title: plural("claim.unexamined", count),
            detail: if is_disk_full {
                t!("error.disk_full").into_owned()
            } else {
                t!("claim.unexamined_hint").into_owned()
            },
        },
        Claim::NoMailbox => Words {
            title: t!("claim.no_mailbox").into_owned(),
            detail: t!("claim.no_mailbox_hint").into_owned(),
        },
        Claim::NotRead { accounts, others } => Words {
            title: if others == 0 {
                t!("claim.none_read").into_owned()
            } else {
                plural("claim.not_read", others as u64)
            },
            detail: not_read(&accounts, session),
        },
        Claim::WasClosed { .. } => Words {
            title: catching_up_words(&claim).unwrap_or_default(),
            detail: String::new(),
        },
        Claim::HistoryIncomplete { read, total } => Words {
            title: t!("claim.not_found_yet").into_owned(),
            detail: history(read, total),
        },
        Claim::NothingCertain {
            unclear,
            pressing,
            doubt,
        } => Words {
            title: if pressing > 0 {
                plural("claim.pressing", pressing)
            } else {
                let count = plural("claim.unclear", unclear);
                format!("{} {count}", t!("claim.not_certain"))
            },
            detail: match doubt.map(|doubt| *doubt) {
                Some(Claim::NotRead { accounts, .. }) => not_read(&accounts, session),
                Some(Claim::HistoryIncomplete { read, total }) => history(read, total),
                Some(doubt) => words(doubt, session).title,
                None => summary(session),
            },
        },
        Claim::Proved {
            mailboxes,
            oldest,
            next,
        } => {
            let age = oldest.map(|at| Utc::now() - at);
            let age = match age.filter(|age| age.num_minutes() > 0) {
                Some(age) if mailboxes == 1 => t!("status.ago", time = span(age)),
                Some(age) => t!("status.oldest", time = span(age)),
                None => t!("status.just_now"),
            };
            let count = mailboxes as u64;
            let checked = plural_with("claim.checked", count, &[("age", &age)]);
            let next = next.map(|(at, title)| {
                let date = DateLabel::new(at).return_words();
                t!("claim.next", date = date, title = title).into_owned()
            });
            Words {
                title: t!("claim.proved").into_owned(),
                detail: [Some(checked), next]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" "),
            }
        }
    }
}

/// Each mailbox with its last check. More than two are one sentence, and the
/// page of the accounts tells them apart.
fn not_read(accounts: &[AccountId], session: &Session) -> String {
    let last = |id: &AccountId| session.health.mailbox(id).and_then(|it| it.last_read());
    if accounts.len() > 2 {
        let count = accounts.len() as u64;
        let all: Option<Vec<_>> = accounts.iter().map(last).collect();
        return match all.and_then(|all| all.into_iter().min()) {
            Some(at) => {
                let (key, name, when) = checked(at);
                let key = format!("claim.all_checked_{key}");
                sentence(&plural_with(&key, count, &[(name, &when)]))
            }
            None => plural("claim.some_never_checked", count),
        };
    }
    let words = accounts.iter().filter_map(|id| {
        let address = &session.account(id)?.address;
        Some(match last(id).map(checked) {
            Some(("at", _, time)) => {
                t!("claim.last_checked_at", account = address, time = time).into_owned()
            }
            Some((_, _, date)) => {
                sentence(&t!("claim.last_checked_on", account = address, date = date))
            }
            None => t!("claim.never_checked", account = address).into_owned(),
        })
    });
    words.collect::<Vec<_>>().join(" ")
}

/// "At 11:01" today, else "on 3 May": which text, its place and the time.
fn checked(at: DateTime<Utc>) -> (&'static str, &'static str, String) {
    let label = DateLabel::new(at);
    if label.date() == Local::now().date_naive() {
        ("at", "time", label.time())
    } else {
        ("on", "date", label.since())
    }
}

fn history(read: u64, total: u64) -> String {
    if total == 0 {
        return t!("claim.history_unknown").into_owned();
    }
    // Never "100 %" while something is missing.
    let percent = (read * 100 / total).min(99);
    t!("claim.history", percent = percent).into_owned()
}

/// "Letter was closed from 23:10 to 08:40. Checked 3 of 12."
pub fn catching_up_words(claim: &Claim) -> Option<String> {
    let Claim::WasClosed {
        from,
        to,
        read,
        total,
    } = claim
    else {
        return None;
    };
    let words = t!(
        "claim.catching_up",
        from = DateLabel::new(*from).short(),
        to = DateLabel::new(*to).time(),
        read = grouped(*read as u64),
        total = grouped(*total as u64)
    );
    Some(words.into_owned())
}
