use crate::{
    model::SpamModel,
    prints::{self, Print},
    tokens::{shown, tokenize},
};

/// The verdict stays neutral until both kinds of mail have been seen this often.
const MIN_EXAMPLES: u32 = 5;
/// Only the most telling words count, so padding a message does not hide it.
const TELLING_TOKENS: usize = 20;
/// Weight of the neutral prior for rare words (Robinson's correction).
const PRIOR_STRENGTH: f64 = 1.0;
const NEUTRAL: f64 = 0.5;
const SERVER_FLAG_SCORE: f32 = 0.99;
/// Below this, the user's training says that the mail is wanted.
const WANTED: f32 = 0.1;
/// Words that are named as a reason.
const MOST_WORDS: usize = 5;

/// The parts of a message the filter looks at.
#[derive(Debug, Clone, Copy)]
pub struct SpamEvidence<'a> {
    pub sender: &'a str,
    /// The name beside the address.
    pub name: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
    pub flagged_by_server: bool,
}

/// What the user said about a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Spam,
    Wanted,
}

/// What the filter thinks of a message.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opinion {
    /// From 0 (wanted) to 1 (spam).
    pub score: f32,
    /// What earlier spam had in common with it: words, or the address or the
    /// domain of the sender. The most telling one comes first. Empty when the
    /// opinion is only that of the server.
    pub words: Vec<String>,
}

/// Scores messages against what the user marked before.
#[derive(Debug, Default)]
pub struct SpamClassifier {
    model: SpamModel,
}

impl SpamClassifier {
    pub fn new(model: SpamModel) -> Self {
        Self { model }
    }

    pub fn model(&self) -> &SpamModel {
        &self.model
    }

    pub fn learn(&mut self, evidence: &SpamEvidence<'_>, verdict: Verdict) {
        self.count(evidence, verdict, |count| count.saturating_add(1));
        let print = Print::of(evidence.name, evidence.subject);
        prints::add(&mut self.model.marked, print, verdict);
    }

    /// Takes back what one `learn` with the same evidence added.
    pub fn forget(&mut self, evidence: &SpamEvidence<'_>, verdict: Verdict) {
        self.count(evidence, verdict, |count| count.saturating_sub(1));
        let print = Print::of(evidence.name, evidence.subject);
        prints::remove(&mut self.model.marked, print, verdict);
        self.model
            .tokens
            .retain(|_, count| count.spam + count.wanted > 0);
    }

    fn count(
        &mut self,
        evidence: &SpamEvidence<'_>,
        verdict: Verdict,
        change: impl Fn(u32) -> u32,
    ) {
        let messages = match verdict {
            Verdict::Spam => &mut self.model.spam_messages,
            Verdict::Wanted => &mut self.model.wanted_messages,
        };
        *messages = change(*messages);
        for token in tokenize(evidence) {
            let count = self.model.tokens.entry(token).or_default();
            let share = match verdict {
                Verdict::Spam => &mut count.spam,
                Verdict::Wanted => &mut count.wanted,
            };
            *share = change(*share);
        }
    }

    /// Whether the user called a mail with this name of the sender or this
    /// subject spam. One such mail is enough.
    pub fn is_like_marked(&self, evidence: &SpamEvidence<'_>) -> bool {
        let print = Print::of(evidence.name, evidence.subject);
        prints::are_against(&self.model.marked, &print)
    }

    /// From 0 (wanted) to 1 (spam); 0 while there is too little to go on.
    pub fn score(&self, evidence: &SpamEvidence<'_>) -> f32 {
        self.judge(evidence).score
    }

    /// The score with the words behind it.
    pub fn judge(&self, evidence: &SpamEvidence<'_>) -> Opinion {
        let learned = self.learned(evidence);
        // The user's own training outranks the server's opinion.
        match (evidence.flagged_by_server, learned) {
            (true, Some(learned)) if learned.score >= WANTED => Opinion {
                score: SERVER_FLAG_SCORE,
                ..learned
            },
            (true, None) => Opinion {
                score: SERVER_FLAG_SCORE,
                words: Vec::new(),
            },
            (_, learned) => learned.unwrap_or_default(),
        }
    }

    fn learned(&self, evidence: &SpamEvidence<'_>) -> Option<Opinion> {
        if self.model.spam_messages < MIN_EXAMPLES || self.model.wanted_messages < MIN_EXAMPLES {
            return None;
        }
        let mut telling: Vec<(f64, String)> = tokenize(evidence)
            .into_iter()
            .filter_map(|token| Some((self.spam_probability(&token)?, token)))
            .collect();
        telling.sort_by(|(left, _), (right, _)| {
            (right - NEUTRAL).abs().total_cmp(&(left - NEUTRAL).abs())
        });
        telling.truncate(TELLING_TOKENS);
        // Summing log-odds avoids the underflow of multiplying probabilities.
        let log_odds: f64 = telling
            .iter()
            .map(|(probability, _)| (probability / (1.0 - probability)).ln())
            .sum();
        let mut words = Vec::new();
        for (_, token) in telling.iter().filter(|(share, _)| *share > NEUTRAL) {
            let word = shown(token);
            if words.len() < MOST_WORDS && !words.iter().any(|known| known == word) {
                words.push(word.to_owned());
            }
        }
        Some(Opinion {
            score: (1.0 / (1.0 + (-log_odds).exp())) as f32,
            words,
        })
    }

    fn spam_probability(&self, token: &str) -> Option<f64> {
        let count = self.model.tokens.get(token)?;
        let in_spam = f64::from(count.spam) / f64::from(self.model.spam_messages);
        let in_wanted = f64::from(count.wanted) / f64::from(self.model.wanted_messages);
        let raw = in_spam / (in_spam + in_wanted);
        let seen = f64::from(count.spam + count.wanted);
        Some((PRIOR_STRENGTH * NEUTRAL + seen * raw) / (PRIOR_STRENGTH + seen))
    }
}

/// Whether two mails, each with the name of its sender and its subject, look
/// like one campaign.
pub fn are_alike(one: (&str, &str), other: (&str, &str)) -> bool {
    Print::of(one.0, one.1).is_like(&Print::of(other.0, other.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence<'a>(sender: &'a str, body: &'a str) -> SpamEvidence<'a> {
        SpamEvidence {
            sender,
            name: "",
            subject: "",
            body,
            flagged_by_server: false,
        }
    }

    fn trained() -> SpamClassifier {
        let mut classifier = SpamClassifier::default();
        for _ in 0..MIN_EXAMPLES {
            classifier.learn(
                &evidence("win@prizes.test", "Вы выиграли приз, заберите бонус казино"),
                Verdict::Spam,
            );
            classifier.learn(
                &evidence(
                    "ann@work.test",
                    "Привет, отчёт по проекту готов, созвон завтра",
                ),
                Verdict::Wanted,
            );
        }
        classifier
    }

    #[test]
    fn learns_to_separate_spam_from_wanted_mail() {
        let classifier = trained();

        let spam = classifier.score(&evidence("new@other.test", "Заберите приз и бонус казино"));
        let wanted = classifier.score(&evidence("bob@work.test", "Созвон по проекту завтра?"));

        assert!(spam > 0.9, "spam scored {spam}");
        assert!(wanted < 0.1, "wanted mail scored {wanted}");
    }

    #[test]
    fn names_the_words_of_earlier_spam() {
        let opinion = trained().judge(&evidence("new@other.test", "Проект: приз и бонус казино"));

        assert!(!opinion.words.is_empty() && opinion.words.len() <= MOST_WORDS);
        for word in &opinion.words {
            assert!(
                ["приз", "бонус", "казино"].contains(&word.as_str()),
                "{word}"
            );
        }
        let flagged = SpamEvidence {
            flagged_by_server: true,
            ..evidence("a@b.test", "приз")
        };
        assert!(SpamClassifier::default().judge(&flagged).words.is_empty());
    }

    #[test]
    fn a_lesson_that_is_taken_back_leaves_nothing() {
        let mut classifier = trained();
        let model = classifier.model().clone();
        let mail = evidence("new@other.test", "Приз и новое слово");

        classifier.learn(&mail, Verdict::Spam);
        classifier.forget(&mail, Verdict::Spam);

        assert_eq!(classifier.model(), &model);
    }

    #[test]
    fn stays_neutral_until_it_has_examples() {
        let mut classifier = SpamClassifier::default();
        classifier.learn(&evidence("a@b.test", "приз бонус"), Verdict::Spam);

        assert_eq!(classifier.score(&evidence("a@b.test", "приз бонус")), 0.0);
    }

    #[test]
    fn user_training_overrides_a_wrong_server_flag() {
        let flagged = SpamEvidence {
            flagged_by_server: true,
            ..evidence("ann@work.test", "отчёт по проекту")
        };

        assert!(trained().score(&flagged) < 0.1);
        assert!(SpamClassifier::default().score(&flagged) > 0.9);
    }
}
