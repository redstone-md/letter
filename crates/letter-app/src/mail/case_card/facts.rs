//! Values with the words they were read from (section 5.4).

use letter_attention::{AnswerWay, Deadline, DeadlineBasis, Party, Standing, What};
use rust_i18n::t;

use super::super::dossier::{CaseFile, Source};
use crate::shared::{dates::DateLabel, plural::plural};

/// One value of the card, in the order in which they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub value: String,
    /// The words of the mail, when the value says them differently.
    pub quote: Option<String>,
    pub notes: Vec<String>,
    /// The place that is marked in the text.
    pub source: Option<Source>,
    pub correction: Option<Correction>,
    /// Read from words that may mean something else.
    pub is_doubtful: bool,
}

/// What a second click on a value changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Correction {
    Date,
    AnswerWay,
}

impl Line {
    fn new(label: &str, value: String) -> Self {
        Self {
            label: t!(label).into_owned(),
            value,
            quote: None,
            notes: Vec::new(),
            source: None,
            correction: None,
            is_doubtful: false,
        }
    }
}

/// Until, otherwise, answer, about, case, sender.
pub fn lines(file: &CaseFile) -> Vec<Line> {
    let lines = [
        until(file),
        otherwise(file),
        Some(answer(file)),
        about(file),
        number(file),
        Some(sender(file)),
    ];
    lines.into_iter().flatten().collect()
}

fn until(file: &CaseFile) -> Option<Line> {
    let content = &file.case.content;
    let Some(due) = &content.due else {
        // Silence about the date would look like "there is time".
        content.consequence.as_ref()?;
        let mut line = Line::new("card.until", t!("card.no_date").into_owned());
        line.correction = Some(Correction::Date);
        return Some(line);
    };
    let value = due.at.map_or_else(
        || t!("card.date_unclear").into_owned(),
        |at| DateLabel::new(at).exact(),
    );
    let mut line = Line::new("card.until", value);
    line.correction = Some(Correction::Date);
    line.notes = notes_on(due);
    if due.basis != DeadlineBasis::SetByUser {
        line.source = file.source_of(&due.quote);
        line.is_doubtful = due.at.is_some() && !content.has_countdown;
        if line.source.is_some() {
            let words = quoted(&due.quote.text);
            if due.at.is_some() {
                // The head of the card names the date already.
                line.value = words;
            } else {
                line.quote = Some(words);
            }
        }
    }
    Some(line)
}

fn notes_on(due: &Deadline) -> Vec<String> {
    let time = |at| DateLabel::new(at).moment();
    let mut notes = Vec::new();
    match due.basis {
        DeadlineBasis::Within {
            from,
            arrived: Some(arrived),
            ..
        } => {
            // The deadline is counted from the earlier of the two.
            notes
                .push(t!("card.two_starts", from = time(from), other = time(arrived)).into_owned());
        }
        DeadlineBasis::Within { from, .. } => {
            notes.push(t!("card.counted", from = time(from)).into_owned());
        }
        DeadlineBasis::AtOnce => notes.push(t!("card.at_once").into_owned()),
        DeadlineBasis::SetByUser => notes.push(t!("card.set_by_you").into_owned()),
        DeadlineBasis::By | DeadlineBasis::Ends | DeadlineBasis::On => {}
    }
    if let Some(other) = due.other_reading {
        let date = DateLabel::new(other).exact();
        notes.push(t!("card.other_reading", date = date).into_owned());
    }
    if due.is_uncertain {
        notes.push(t!("card.arrival_unsure").into_owned());
    }
    notes
}

fn otherwise(file: &CaseFile) -> Option<Line> {
    let consequence = file.case.content.consequence.as_ref()?;
    let source = file.source_of(consequence)?;
    let mut line = Line::new("card.otherwise", quoted(&consequence.text));
    line.source = Some(source);
    Some(line)
}

fn answer(file: &CaseFile) -> Line {
    let set = file.organisation.as_ref().map(|known| known.answer_way);
    let is_set = set.is_some_and(|way| way != AnswerWay::Unknown);
    let way = file.answer_way();
    let is_both = file.takes_mail_too();
    let words = if is_both {
        t!("card.in_panel_or_mail").into_owned()
    } else {
        answer_words(way)
    };
    let mut line = Line::new("card.answer", words);
    if matches!(file.case.content.party, Party::Organisation(_)) {
        line.correction = Some(Correction::AnswerWay);
    }
    if is_set {
        line.notes.push(t!("card.set_by_you").into_owned());
        return line;
    }
    // Of two ways the one that would be doubted is proved.
    let way = if is_both { AnswerWay::Mail } else { way };
    if let Some((source, words)) = found(file, |what| *what == What::AnswerWay(way)) {
        line.quote = Some(quoted(&words));
        line.source = Some(source);
    }
    line
}

pub fn answer_words(way: AnswerWay) -> String {
    let key = match way {
        AnswerWay::Mail => "card.by_mail",
        AnswerWay::Panel => "card.in_panel",
        AnswerWay::Unknown => "card.way_unknown",
    };
    t!(key).into_owned()
}

fn about(file: &CaseFile) -> Option<Line> {
    let objects = file.case.content.objects.iter();
    let named: Vec<_> = objects
        .filter_map(|object| {
            let is_it = |what: &What| matches!(what, What::Names(named) if named == object);
            Some((object.value.clone(), found(file, is_it)?.0))
        })
        .collect();
    let source = named.first()?.1.clone();
    let names: Vec<_> = named.into_iter().map(|(name, _)| name).collect();
    let mut line = Line::new("card.about", names.join(", "));
    line.source = Some(source);
    Some(line)
}

fn number(file: &CaseFile) -> Option<Line> {
    let number = file.case.content.case_number.as_ref()?;
    let is_it = |what: &What| matches!(what, What::CaseNumber(found) if found == number);
    let (source, _) = found(file, is_it)?;
    let mut line = Line::new("card.number", number.clone());
    line.source = Some(source);
    let count = file.case.messages.len();
    line.notes.push(if count == 1 {
        t!("card.first_mail").into_owned()
    } else {
        plural("card.mails", count as u64)
    });
    Some(line)
}

/// How long they have been writing. Nothing here praises a sender.
fn sender(file: &CaseFile) -> Line {
    let history = &file.history;
    let value = match history.first_seen {
        Some(first) if history.count > 1 => {
            let since = DateLabel::new(first).beginning();
            let mails = plural("card.mails", u64::from(history.count));
            t!("card.writes_since", since = since, mails = mails).into_owned()
        }
        _ => t!("card.first_from").into_owned(),
    };
    let mut line = Line::new("card.sender", value);
    let standing = file.letters.iter().find_map(|(_, letter)| {
        let facts = letter.facts.as_ref().filter(|_| !letter.is_outgoing)?;
        Some(facts.sender.standing)
    });
    if standing.is_some_and(|standing| standing != Standing::Proven) {
        line.notes.push(t!("card.not_confirmed").into_owned());
    }
    line
}

impl CaseFile {
    /// The mail names the panel and an answer by mail, and the user has not
    /// said which one counts.
    pub(super) fn takes_mail_too(&self) -> bool {
        let set = self.organisation.as_ref().map(|known| known.answer_way);
        let names = |way| found(self, |what| *what == What::AnswerWay(way)).is_some();
        set.is_none_or(|way| way == AnswerWay::Unknown)
            && names(AnswerWay::Panel)
            && names(AnswerWay::Mail)
    }
}

/// The newest words that say something, with their place.
fn found(file: &CaseFile, is_it: impl Fn(&What) -> bool) -> Option<(Source, String)> {
    file.letters.iter().find_map(|(id, letter)| {
        let findings = &letter.facts.as_ref()?.text.findings;
        let finding = findings.iter().find(|finding| is_it(&finding.what))?;
        let words = letter.words(finding.source)?.to_owned();
        let source = Source {
            message: *id,
            range: finding.source,
        };
        Some((source, words))
    })
}

fn quoted(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    t!("card.quote", words = words).into_owned()
}

#[cfg(test)]
mod tests {
    use letter_attention::{CaseState, Ledger};
    use letter_settings::Settings;

    use super::*;
    use crate::{app::services::Services, mail::dossier::DossierReader};

    #[test]
    fn every_quote_of_the_sample_mail_is_found_in_its_text() {
        let services = Services::demo(&Settings::default()).expect("the demo");
        let reader = DossierReader::new(&services, Settings::default().notifications);
        let now = chrono::Utc::now();
        let cases = services.work.cases(CaseState::NeedsMe, now).expect("cases");
        let mut quotes = 0;
        for case in &cases {
            let key = case.messages.last().expect("a message");
            let id = services.store.ids_of(key).expect("copies")[0];
            let message = services.store.message(id).expect("the message");
            let dossier = reader.read(&[message], None).expect("a dossier");
            let file = dossier.case.expect("its case");

            let lines = lines(&file);

            assert_eq!(file.case.id, case.id);
            assert_eq!(
                lines.iter().any(|line| line.label == t!("card.otherwise")),
                case.content.consequence.is_some(),
            );
            quotes += lines.iter().filter(|line| line.source.is_some()).count();
            assert!(
                lines
                    .iter()
                    .all(|line| line.quote.is_none() || line.source.is_some())
            );
        }
        assert!(
            cases.len() > 2 && quotes >= cases.len() - 1,
            "{quotes} quotes"
        );
    }
}
