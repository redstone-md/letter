//! The report of a dry run: one local page without scripts or addresses of
//! other pages. It holds subjects and quotes only when the user asked for them.

use rust_i18n::t;

use super::findings::Findings;

mod cases;
mod cost;
mod html;
mod mailboxes;
mod summary;
mod unclear;

/// More lines a day in Unclear than this, and the rules have to change.
const MOST_LINES: usize = 30;
/// Seconds after which an unfinished report is loaded again.
pub const RENEWED: u64 = 30;

const STYLE: &str = include_str!("report/page.css");

/// How much of the mail the report may repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// Names of senders, dates and reasons.
    Names,
    /// Also subjects and the sentences that decided.
    Text,
}

/// What did not work, beside the mailboxes.
#[derive(Debug, Default)]
pub struct Problems {
    /// Messages without a place.
    pub missing: u64,
    /// Messages that were not judged a second time because the run was stopped.
    pub left: u64,
    pub faults: Vec<String>,
}

/// Writes the page in the language of the program.
pub fn page(findings: &Findings, problems: &Problems, detail: Detail) -> String {
    let renewal = match findings.ended {
        None => format!("<meta http-equiv=\"refresh\" content=\"{RENEWED}\">"),
        Some(_) => String::new(),
    };
    let body = [
        summary::head(findings, detail),
        summary::tiles(findings),
        summary::problems(problems),
        mailboxes::not_read(&findings.mailboxes),
        mailboxes::partly_read(&findings.mailboxes),
        cases::section_of(findings, detail),
        unclear::days(&findings.unclear, detail),
        unclear::sorts(&findings.unclear),
        unclear::reasons(&findings.unclear),
        mailboxes::all(&findings.mailboxes),
        cost::places(&findings.places),
        cost::section_of(findings),
    ]
    .concat();
    format!(
        "<!DOCTYPE html>\n<html lang=\"{language}\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" \
         content=\"default-src 'none'; style-src 'unsafe-inline'\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{renewal}\
         <title>{title}</title><style>{STYLE}</style></head>\
         <body><main>{body}</main></body></html>\n",
        language = &*rust_i18n::locale(),
        title = t!("dry_run.title"),
    )
}
