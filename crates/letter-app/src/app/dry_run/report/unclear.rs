//! Unclear by day, by group and by reason.

use std::collections::HashMap;

use chrono::{Local, NaiveDate, NaiveTime, TimeZone};
use letter_language::Rules;
use rust_i18n::t;

use super::{
    super::findings::{Day, UnclearMail, Undecided, reason_key},
    Detail, MOST_LINES,
    cases::reason_words,
    html::{escape, folded, foreign, head, number_head, section, table},
};
use crate::shared::{
    dates::DateLabel,
    plural::{grouped, plural},
};

/// Mails of one day that are listed.
const LISTED: usize = 200;
/// Senders that are named for one group.
const SENDERS: usize = 5;

pub fn days(unclear: &Undecided, detail: Detail) -> String {
    let most = unclear.days.iter().map(|day| day.lines).max().unwrap_or(0);
    let scale = most.max(MOST_LINES);
    let mut body: String = unclear.days.iter().map(|day| bar(day, scale)).collect();
    body = format!("<div class=\"days\" role=\"table\">{}{body}</div>", heads());
    let mut lists = String::new();
    for day in unclear.days.iter().filter(|day| day.mails > 0) {
        let mails = unclear.mails.iter();
        let mails: Vec<_> = mails
            .filter(|mail| mail.at.with_timezone(&Local).date_naive() == day.date)
            .collect();
        let title = format!(
            "{}: {}",
            label(day.date),
            plural("health.messages", day.mails as u64)
        );
        lists.push_str(&folded(&title, &list(&mails, detail)));
    }
    if !lists.is_empty() {
        body.push_str(&format!(
            "<h3>{}</h3>{lists}",
            escape(&t!("dry_run.unclear.list"))
        ));
    }
    if unclear.older() > 0 {
        let older = plural("dry_run.unclear.older", unclear.older());
        body.push_str(&format!("<p class=\"muted\">{}</p>", escape(&older)));
    }
    let hint = t!("dry_run.unclear.hint", most = MOST_LINES);
    section(&t!("dry_run.unclear.title"), &hint, &body)
}

fn heads() -> String {
    let heads: String = [
        t!("dry_run.unclear.day"),
        t!("dry_run.unclear.lines"),
        t!("dry_run.unclear.mails"),
        t!("dry_run.unclear.cases"),
    ]
    .iter()
    .map(|head| format!("<span role=\"columnheader\">{}</span>", escape(head)))
    .collect();
    format!("<div role=\"row\" class=\"heads\">{heads}</div>")
}

fn bar(day: &Day, scale: usize) -> String {
    let width = day.lines * 100 / scale.max(1);
    let is_bad = day.lines > MOST_LINES;
    let sorts: Vec<_> = day
        .sorts
        .iter()
        .map(|(sort, share)| format!("{} {}", sort_name(sort.key()), share.lines))
        .collect();
    let warning = match is_bad {
        true => format!(" <em>{}</em>", escape(&t!("dry_run.unclear.too_many"))),
        false => String::new(),
    };
    format!(
        "<div role=\"row\"><span role=\"cell\">{day_name}</span><span role=\"cell\" class=\"lines\">\
         <span class=\"track\"><i{bad} style=\"width:{width}%\"></i></span><b>{lines}</b>{warning}\
         <small>{sorts}</small></span><span role=\"cell\" class=\"number\">{mails}</span>\
         <span role=\"cell\" class=\"number\">{cases}</span></div>",
        day_name = escape(&label(day.date)),
        bad = if is_bad { " class=\"bad\"" } else { "" },
        lines = day.lines,
        sorts = escape(&sorts.join(" · ")),
        mails = day.mails,
        cases = day.cases,
    )
}

fn list(mails: &[&UnclearMail], detail: Detail) -> String {
    let rows: String = mails
        .iter()
        .take(LISTED)
        .map(|mail| {
            let text = match detail {
                Detail::Names => String::new(),
                Detail::Text => {
                    format!(
                        "<div class=\"text\"><b>{}</b></div>",
                        foreign(&mail.subject)
                    )
                }
            };
            format!(
                "<tr><td>{time}</td><td>{who}<br><small>{address}</small></td>\
                 <td>{why}{text}</td><td>{sort}</td><td>{mailbox}</td></tr>",
                time = escape(&DateLabel::new(mail.at).time()),
                who = foreign(&mail.who),
                address = foreign(&mail.address),
                why = escape(&reason_words(&mail.reasons)),
                sort = escape(&sort_name(mail.sort.key())),
                mailbox = foreign(mail.account.as_str()),
            )
        })
        .collect();
    let heads = [
        head(&t!("dry_run.unclear.time")),
        head(&t!("dry_run.cases.who")),
        head(&t!("dry_run.cases.why")),
        head(&t!("dry_run.sorts.group")),
        head(&t!("dry_run.cases.mailbox")),
    ];
    let mut body = table(&heads, &rows);
    if let Some(rest @ 1..) = mails.len().checked_sub(LISTED) {
        let more = plural("dry_run.unclear.more", rest as u64);
        body.push_str(&format!("<p class=\"muted\">{}</p>", escape(&more)));
    }
    body
}

pub fn sorts(unclear: &Undecided) -> String {
    if unclear.mails.is_empty() {
        return String::new();
    }
    let days = unclear.days.len().max(1) as f64;
    let rows: String = unclear
        .sorts()
        .iter()
        .map(|(sort, share)| {
            let mails = unclear.mails.iter().filter(|mail| mail.sort == *sort);
            format!(
                "<tr><th scope=\"row\">{name}</th><td class=\"number\">{mails}</td>\
                 <td class=\"number\">{lines}</td><td class=\"number\">{daily}</td>\
                 <td>{senders}</td></tr>",
                name = escape(&sort_name(sort.key())),
                mails = grouped(share.mails as u64),
                lines = grouped(share.lines as u64),
                daily = Rules::current().decimal(share.lines as f64 / days),
                senders = senders(mails),
            )
        })
        .collect();
    let heads = [
        head(&t!("dry_run.sorts.group")),
        number_head(&t!("dry_run.sorts.mails")),
        number_head(&t!("dry_run.sorts.lines")),
        number_head(&t!("dry_run.sorts.daily")),
        head(&t!("dry_run.sorts.senders")),
    ];
    let hint = plural("dry_run.sorts.texts", unclear.texts as u64);
    section(&t!("dry_run.sorts.title"), &hint, &table(&heads, &rows))
}

/// The most frequent ones: `Host Nord (12), PayService (3)`.
fn senders<'a>(mails: impl Iterator<Item = &'a UnclearMail>) -> String {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for mail in mails {
        *counts.entry(&mail.who).or_default() += 1;
    }
    let names: Vec<_> = most_frequent(counts.into_iter())
        .into_iter()
        .take(SENDERS)
        .map(|(who, count)| format!("{} ({count})", foreign(who)))
        .collect();
    names.join(", ")
}

/// Which reason keeps how much mail here: it tells which rule is too strict.
pub fn reasons(unclear: &Undecided) -> String {
    if unclear.mails.is_empty() {
        return String::new();
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for mail in &unclear.mails {
        let key = mail.reasons.first().map_or("not_analysed", reason_key);
        *counts.entry(key).or_default() += 1;
    }
    let rows: String = most_frequent(counts.into_iter())
        .into_iter()
        .map(|(key, count)| {
            let name = escape(&t!(format!("dry_run.reason.{key}")));
            let count = grouped(count as u64);
            format!("<tr><th scope=\"row\">{name}</th><td class=\"number\">{count}</td></tr>")
        })
        .collect();
    let heads = [
        head(&t!("dry_run.reasons.reason")),
        number_head(&t!("dry_run.sorts.mails")),
    ];
    let hint = t!("dry_run.reasons.hint");
    let body = format!("<div class=\"slim\">{}</div>", table(&heads, &rows));
    section(&t!("dry_run.reasons.title"), &hint, &body)
}

fn most_frequent<'a>(counts: impl Iterator<Item = (&'a str, usize)>) -> Vec<(&'a str, usize)> {
    let mut counts: Vec<_> = counts.collect();
    counts.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(other.0)));
    counts
}

fn sort_name(key: &str) -> String {
    t!(format!("dry_run.sort.{key}")).into_owned()
}

/// `Today, 28 December`.
fn label(date: NaiveDate) -> String {
    // Noon exists on every day, midnight does not.
    let noon = date.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default());
    let noon = Local.from_local_datetime(&noon).earliest();
    noon.map_or_else(
        || date.to_string(),
        |noon| DateLabel::new(noon.to_utc()).day_heading(),
    )
}
