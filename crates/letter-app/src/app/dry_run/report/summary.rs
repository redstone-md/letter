//! What the reader learns first.

use letter_language::Rules;
use rust_i18n::t;

use super::{
    super::{
        engine::Ended,
        findings::{Findings, MailboxFinding},
    },
    Detail, MOST_LINES, Problems, cost,
    html::{escape, section},
};
use crate::shared::{
    dates::DateLabel,
    plural::{grouped, plural},
};

pub fn head(findings: &Findings, detail: Detail) -> String {
    let is_whole = findings.mailboxes.iter().all(|it| it.is_whole());
    let damaged = findings.damaged();
    let state = match findings.ended {
        None => t!("dry_run.state.reading"),
        Some(Ended::Complete) if is_whole && damaged > 0 => {
            plural("dry_run.state.but_damaged", damaged).into()
        }
        Some(Ended::Complete) if is_whole => t!("dry_run.state.complete"),
        Some(Ended::Complete) => t!("dry_run.state.partly"),
        Some(Ended::TimeIsUp) => t!("dry_run.state.time_is_up"),
        Some(Ended::Stopped) => t!("dry_run.state.stopped"),
        Some(Ended::Failed) => t!("dry_run.state.failed"),
    };
    let holds = match detail {
        Detail::Names => t!("dry_run.holds_names"),
        Detail::Text => t!("dry_run.holds_text"),
    };
    let mut notes = vec![holds, t!("dry_run.fresh")];
    if findings
        .mailboxes
        .iter()
        .any(|it| it.account.checks_signatures)
    {
        notes.push(t!("dry_run.asks_dns"));
    }
    let notes: String = notes
        .iter()
        .map(|note| format!("<li>{}</li>", escape(note)))
        .collect();
    format!(
        "<header><h1>{title}</h1><p class=\"muted\">{date}</p><p class=\"state\">{state}</p>\
         <p class=\"promise\">{promise}</p><ul class=\"muted\">{notes}</ul></header>",
        title = escape(&t!("dry_run.title")),
        date = escape(&DateLabel::new(findings.at).full()),
        state = escape(&state),
        promise = escape(&t!("dry_run.promise")),
    )
}

pub fn tiles(findings: &Findings) -> String {
    let unclear = &findings.unclear;
    let worst = unclear.days.iter().map(|day| day.lines).max().unwrap_or(0);
    let (read, total) = (findings.read_mailboxes(), findings.mailboxes.len());
    let on_servers = findings.mailboxes.iter().map(|it| it.remote).sum();
    let texts = |it: &MailboxFinding| it.local.saturating_sub(it.without_text);
    let here = findings.mailboxes.iter().map(texts).sum();
    let first = match findings.cost.tally.first_find {
        Some(time) => t!("dry_run.tile.first_find", time = cost::length(time)),
        None => t!("dry_run.tile.no_find"),
    };
    // One such day is enough: the average hides it.
    let is_too_much = worst > MOST_LINES;
    let mailboxes_note = if read < total {
        t!("dry_run.tile.not_all")
    } else if findings.damaged() > 0 {
        plural("dry_run.but_damaged", findings.damaged()).into()
    } else {
        t!("dry_run.tile.all")
    };
    let tiles = [
        tile(
            &grouped(findings.cases.len() as u64),
            &plural("dry_run.tile.cases", findings.cases.len() as u64),
            &first,
            false,
        ),
        tile(
            &Rules::current().decimal(unclear.daily()),
            &t!("dry_run.tile.unclear"),
            &t!("dry_run.tile.goal", most = MOST_LINES, worst = worst),
            is_too_much,
        ),
        tile(
            &t!("dry_run.tile.part", part = read, total = total),
            &t!("dry_run.tile.mailboxes"),
            &mailboxes_note,
            read < total,
        ),
        tile(
            &grouped(here),
            &t!("dry_run.tile.messages"),
            &t!("dry_run.tile.on_servers", total = grouped(on_servers)),
            false,
        ),
    ];
    format!("<div class=\"tiles\">{}</div>", tiles.concat())
}

fn tile(number: &str, name: &str, note: &str, is_bad: bool) -> String {
    format!(
        "<div class=\"tile{bad}\"><b>{number}</b><span>{name}</span><small>{note}</small></div>",
        bad = if is_bad { " bad" } else { "" },
        number = escape(number),
        name = escape(name),
        note = escape(note),
    )
}

/// Faults of the program itself. Nothing when all is well.
pub fn problems(problems: &Problems) -> String {
    let mut lines = problems.faults.clone();
    if problems.missing > 0 {
        lines.insert(0, plural("dry_run.missing", problems.missing));
    }
    if problems.left > 0 {
        lines.push(plural("dry_run.left", problems.left));
    }
    if lines.is_empty() {
        return String::new();
    }
    let lines: String = lines
        .iter()
        .map(|line| format!("<li>{}</li>", escape(line)))
        .collect();
    let lines = format!("<ul class=\"lost\">{lines}</ul>");
    section(&t!("dry_run.problems"), "", &lines)
}
