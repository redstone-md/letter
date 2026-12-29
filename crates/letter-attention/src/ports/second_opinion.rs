use letter_core::MessageContent;

use crate::model::look::Look;

/// Another reader of the text, who does not depend on lists of words. The rules
/// ask it only about mail they have nothing against, and it can only bring that
/// mail into sight.
pub trait SecondOpinion: Send + Sync {
    /// Sentences of the text that stand in `known`, each on one line, are left
    /// out. `None` when there are no words to read.
    fn look(&self, content: &MessageContent, known: &[String]) -> Option<Look>;
}
