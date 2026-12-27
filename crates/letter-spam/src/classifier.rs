use crate::{model::SpamModel, tokens::tokenize};

/// The verdict stays neutral until both kinds of mail have been seen this often.
const MIN_EXAMPLES: u32 = 5;
/// Only the most telling words count, so padding a message does not hide it.
const TELLING_TOKENS: usize = 20;
/// Weight of the neutral prior for rare words (Robinson's correction).
const PRIOR_STRENGTH: f64 = 1.0;
const NEUTRAL: f64 = 0.5;
const SERVER_FLAG_SCORE: f32 = 0.99;

/// The parts of a message the filter looks at.
#[derive(Debug, Clone, Copy)]
pub struct SpamEvidence<'a> {
    pub sender: &'a str,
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
        match verdict {
            Verdict::Spam => self.model.spam_messages += 1,
            Verdict::Wanted => self.model.wanted_messages += 1,
        }
        for token in tokenize(evidence) {
            let count = self.model.tokens.entry(token).or_default();
            match verdict {
                Verdict::Spam => count.spam += 1,
                Verdict::Wanted => count.wanted += 1,
            }
        }
    }

    /// From 0 (wanted) to 1 (spam); 0 while there is too little to go on.
    pub fn score(&self, evidence: &SpamEvidence<'_>) -> f32 {
        let learned = self.learned_score(evidence);
        // The user's own training outranks the server's opinion.
        match (evidence.flagged_by_server, learned) {
            (_, Some(score)) if score < 0.1 => score,
            (true, _) => SERVER_FLAG_SCORE,
            (false, score) => score.unwrap_or_default(),
        }
    }

    fn learned_score(&self, evidence: &SpamEvidence<'_>) -> Option<f32> {
        if self.model.spam_messages < MIN_EXAMPLES || self.model.wanted_messages < MIN_EXAMPLES {
            return None;
        }
        let mut probabilities: Vec<f64> = tokenize(evidence)
            .iter()
            .filter_map(|token| self.spam_probability(token))
            .collect();
        probabilities
            .sort_by(|left, right| (right - NEUTRAL).abs().total_cmp(&(left - NEUTRAL).abs()));
        // Summing log-odds avoids the underflow of multiplying probabilities.
        let log_odds: f64 = probabilities
            .iter()
            .take(TELLING_TOKENS)
            .map(|probability| (probability / (1.0 - probability)).ln())
            .sum();
        Some((1.0 / (1.0 + (-log_odds).exp())) as f32)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence<'a>(sender: &'a str, body: &'a str) -> SpamEvidence<'a> {
        SpamEvidence {
            sender,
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
