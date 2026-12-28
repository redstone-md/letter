//! Repeatable random numbers and texts.

const SYLLABLES: [&str; 20] = [
    "ka", "ro", "mi", "ser", "ver", "ab", "tik", "ет", "ро", "ни", "ла", "při", "šlo", "ová",
    "net", "dom", "ing", "ta", "ло", "ст",
];
const VOCABULARY: usize = 50_000;

pub struct Words {
    state: u64,
    vocabulary: Vec<String>,
}

impl Words {
    pub fn new() -> Self {
        let mut words = Self {
            state: 7,
            vocabulary: Vec::with_capacity(VOCABULARY),
        };
        for _ in 0..VOCABULARY {
            let length = 1 + words.below(5);
            let word = (0..length)
                .map(|_| SYLLABLES[words.below(SYLLABLES.len())])
                .collect();
            words.vocabulary.push(word);
        }
        words
    }

    /// A number from 0 to 1, by xorshift.
    pub fn share(&mut self) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn below(&mut self, end: usize) -> usize {
        ((self.share() * end as f64) as usize).min(end.saturating_sub(1))
    }

    /// Small numbers are drawn far more often, as words and senders are.
    pub fn often_small(&mut self, end: usize) -> usize {
        let share = self.share();
        (((end as f64 + 3.0) / 3.0).powf(share) * 3.0 - 3.0) as usize % end
    }

    pub fn text(&mut self, length: usize) -> String {
        let mut text = String::with_capacity(length * 8);
        for index in 0..length {
            if index > 0 {
                text.push(' ');
            }
            let word = self.often_small(VOCABULARY);
            text.push_str(&self.vocabulary[word]);
        }
        text
    }

    pub fn word(&self, index: usize) -> &str {
        &self.vocabulary[index % VOCABULARY]
    }
}
