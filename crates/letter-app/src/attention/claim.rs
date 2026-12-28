//! What may honestly be said while no case is open (section 7.1).

use chrono::Utc;
use gpui::{App, Div, div, prelude::*};
use letter_accounts::AccountId;
use rust_i18n::t;

use super::envelope::closed_envelope;
use crate::{
    accounts::summary,
    session::{Session, attention::Claim},
    shared::{
        dates::DateLabel,
        due::span,
        palette::Palette,
        plural::plural,
        ui::{TypeScale, dp},
    },
};

/// The sentence, and what it rests on.
struct Words {
    title: String,
    detail: String,
}

/// The place of the cases when there are none.
pub fn claim_block(session: &Session, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let words = match session.claim() {
        Some(claim) => words(claim, session),
        None if session.attention.is_unreadable => Words {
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
        .flex()
        .items_center()
        .gap(dp(36.))
        .child(closed_envelope(cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().type_heading().child(words.title))
                .when(!words.detail.is_empty(), |this| {
                    this.child(
                        div()
                            .pt(dp(4.))
                            .type_body()
                            .text_color(palette.muted)
                            .child(words.detail),
                    )
                }),
        )
}

fn words(claim: Claim, session: &Session) -> Words {
    match claim {
        Claim::BalanceOff { count } => Words {
            title: format!("{}.", plural("now.no_place", count)),
            detail: summary(session),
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
        Claim::NothingCertain { unclear } => Words {
            title: format!(
                "{} {}",
                t!("claim.not_certain"),
                t!("claim.unclear", count = unclear)
            ),
            detail: summary(session),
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
            let checked = plural("claim.checked", count).replace("%{age}", &age);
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

fn not_read(accounts: &[AccountId], session: &Session) -> String {
    let words = accounts.iter().filter_map(|id| {
        let address = &session.account(id)?.address;
        let last = session.health.mailbox(id).and_then(|it| it.last_read());
        Some(match last {
            Some(at) => {
                let date = DateLabel::new(at).since();
                t!("claim.last_checked", account = address, date = date).into_owned()
            }
            None => t!("claim.never_checked", account = address).into_owned(),
        })
    });
    words.collect::<Vec<_>>().join(" ")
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
        read = read,
        total = total
    );
    Some(words.into_owned())
}
