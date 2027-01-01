//! Notices of a code forge about a talk: comments, reviews, mentions.

use std::{ops::Range, sync::LazyLock};

use letter_core::{AlternativeKind, MessageContent, SourceRange, TextPart};
use regex::Regex;

use crate::{
    domain::{mask::one_line, structure::fault},
    model::finding::{Finding, Loss, What},
};

/// The forge names the reason in Cc: `author@noreply.forge.example`. Reports of
/// runs (`ci_activity`) and of weak spots (`security_alert`) are no talk, and
/// their words count as they stand.
const TALK: [&str; 11] = [
    "assign",
    "author",
    "comment",
    "manual",
    "mention",
    "push",
    "review_requested",
    "state_change",
    "subscribed",
    "team_mention",
    "your_activity",
];

/// Text that Markdown shows as code: a fenced block, a tag, a line in quotes. A
/// fence that never closes, or that stands inside a line ("```npm test``` is
/// red"), opens no block: the words after it are said to the reader.
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?ms)^[ \t]*`{3,}[^`\n]*\n.*?^[ \t]*`{3,}[ \t\r]*$",
        r"|^[ \t]*~{3,}[^~\n]*\n.*?^[ \t]*~{3,}[ \t\r]*$",
        r"|(?i)<(?:code|pre)\b[^<>]{0,200}>.*?</(?:code|pre)>|`[^`\n]{1,500}`",
    ))
    .expect("constant pattern")
});
/// Shorter lines stand in a text by chance as well.
const LEAST_LINE: usize = 8;
const SIGNS_OF_CODE: [char; 11] = ['(', ')', '{', '}', '[', ']', '=', ';', '<', '>', '"'];
const LEAST_WORDS: usize = 4;

/// Takes out of `findings` what only code or a reviewing program says.
///
/// Code speaks of nobody's account, but people also paste a notice between the
/// fences: its sentences keep the mail in sight, and one with a day counts as it
/// stands. A program that comments ("reviewer[bot]")
/// writes about the changed program, so its losses are none of the reader and
/// its days no dates; they only keep the mail in sight. A failed run or
/// deployment that it reports is one all the same, and so is what it asks for.
pub fn without_code(content: &MessageContent, findings: &mut Vec<Finding>) {
    if !is_talk(content) {
        return;
    }
    let code = Code::of(content);
    let is_by_program = is_by_program(content);
    let days: Vec<_> = findings
        .iter()
        .filter(|found| matches!(found.what, What::Deadline(_)))
        .map(|found| found.source)
        .collect();
    findings.retain_mut(|found| {
        let is_loss = matches!(found.what, What::Loss(_));
        if code.holds(content, found.source) {
            let line = Line::around(content, found.source);
            if !is_by_program && line.is_notice(&days) {
                return true;
            }
            // The log of a failure is code too.
            let is_kept = is_loss && is_failure(content, found);
            let is_said = is_loss || is_asked(&found.what);
            if is_kept || (is_said && line.is_prose()) {
                found.what = What::Withdrawn;
                return true;
            }
            return !(is_said || is_of_mail(&found.what));
        }
        if !is_by_program {
            return true;
        }
        if is_loss && !is_failure(content, found) {
            found.what = What::Withdrawn;
        }
        !matches!(found.what, What::Deadline(_))
    });
}

fn is_asked(what: &What) -> bool {
    matches!(what, What::Deadline(_) | What::Demand | What::Request)
}

fn is_of_mail(what: &What) -> bool {
    matches!(what, What::Question | What::Notable | What::Withdrawn)
}

/// One line of code, and where it stands.
struct Line<'a> {
    text: &'a str,
    place: SourceRange,
}

impl<'a> Line<'a> {
    fn around(content: &'a MessageContent, source: SourceRange) -> Self {
        let text = content.text_of(source.part).unwrap_or_default();
        let line = line_around(text, source.start..source.end);
        Self {
            text: text.get(line.clone()).unwrap_or_default(),
            place: SourceRange {
                part: source.part,
                start: line.start,
                end: line.end,
            },
        }
    }

    /// Words of a person and no statement, comment or changed line.
    fn is_prose(&self) -> bool {
        let line = self
            .text
            .trim_matches(|sign: char| sign == '`' || sign.is_whitespace());
        let begins_well = line.starts_with(|first: char| first.is_alphanumeric());
        begins_well
            && !line.contains(SIGNS_OF_CODE)
            && line.split_whitespace().count() >= LEAST_WORDS
    }

    /// "Your domain expires on 30 December": what a registrar wrote.
    fn is_notice(&self, days: &[SourceRange]) -> bool {
        let is_here = |day: &SourceRange| {
            day.part == self.place.part
                && self.place.start <= day.start
                && day.end <= self.place.end
        };
        self.is_prose() && days.iter().any(is_here)
    }
}

fn is_talk(content: &MessageContent) -> bool {
    let mut copies = content.cc.iter().map(|copy| copy.email.as_str());
    copies.any(|email| {
        let address = email.split_once("@noreply.");
        address.is_some_and(|(reason, _)| TALK.iter().any(|talk| talk.eq_ignore_ascii_case(reason)))
    })
}

fn is_by_program(content: &MessageContent) -> bool {
    let name = content.sender().name.trim().to_lowercase();
    name.ends_with("[bot]")
}

/// "Deployment failed": the loss that a report of a failure is read as.
fn is_failure(content: &MessageContent, found: &Finding) -> bool {
    if found.what == What::Loss(Loss::Fault) {
        return true;
    }
    let text = content.text_of(found.source.part).unwrap_or_default();
    let line = line_around(text, found.source.start..found.source.end);
    fault(text.get(line).unwrap_or_default()).is_some()
}

/// The code of a mail. Only the plain text still shows which text is code; the
/// same line in the text of the page is code as well.
struct Code {
    plain: Vec<Range<usize>>,
    lines: Vec<String>,
}

impl Code {
    fn of(content: &MessageContent) -> Self {
        let plain = content
            .alternatives
            .iter()
            .find(|part| part.kind == AlternativeKind::Plain);
        let text = plain.map(|part| part.text.as_str()).unwrap_or_default();
        let plain: Vec<_> = CODE.find_iter(text).map(|found| found.range()).collect();
        let lines = plain.iter().flat_map(|code| text[code.clone()].lines());
        let lines = lines.map(one_line).filter(|line| line.len() >= LEAST_LINE);
        Self {
            lines: lines.collect(),
            plain,
        }
    }

    fn holds(&self, content: &MessageContent, source: SourceRange) -> bool {
        match source.part {
            TextPart::Plain => self
                .plain
                .iter()
                .any(|code| code.start <= source.start && source.end <= code.end),
            TextPart::Html => {
                let text = content.text_of(source.part).unwrap_or_default();
                let line = line_around(text, source.start..source.end);
                let line = one_line(text.get(line).unwrap_or_default());
                line.len() >= LEAST_LINE && self.lines.contains(&line)
            }
            _ => false,
        }
    }
}

fn line_around(text: &str, words: Range<usize>) -> Range<usize> {
    let start = text
        .get(..words.start)
        .and_then(|before| before.rfind('\n'));
    let end = text.get(words.end..).and_then(|after| after.find('\n'));
    start.map_or(0, |at| at + 1)..end.map_or(text.len(), |at| words.end + at)
}
