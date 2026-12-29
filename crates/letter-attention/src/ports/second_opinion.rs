use letter_core::MessageContent;

use crate::model::{language::Language, look::Look};

/// Another reader of the text, who does not depend on lists of words. The rules
/// ask it only about mail they have nothing against. It brings such mail into
/// sight, and it lets pass only what `may_clear` allows.
pub trait SecondOpinion: Send + Sync {
    /// Sentences of the text that stand in `known`, each on one line, are left
    /// out. `None` when there are no words to read.
    fn look(&self, content: &MessageContent, known: &[String]) -> Option<Look>;

    /// Whether it was measured to be good enough in this language to say that
    /// nothing is in a mail. Nobody is until measured.
    fn may_clear(&self, _language: Language) -> bool {
        false
    }
}
