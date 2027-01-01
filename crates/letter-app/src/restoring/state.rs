use std::{cell::RefCell, collections::HashMap, sync::Arc};

use letter_core::{Alternative, Section};
use letter_language::{LostLetters, Mended, Vocabulary};
use letter_mail::MessageId;
use letter_translate::Translated;

/// `Session::area::<Restorations>`. In memory only, like a translation.
#[derive(Default)]
pub struct Restorations {
    /// Mail that was looked at, with the length of its text then.
    pub(super) seen: HashMap<MessageId, Seen>,
    pub(super) words: HashMap<String, Arc<Vocabulary>>,
    /// Grows whenever a view may have to show something else.
    pub revision: u64,
}

pub(super) struct Seen {
    pub length: usize,
    pub state: State,
}

pub(super) enum State {
    Looking,
    Intact,
    Damaged(Damage),
}

/// What is known of a mail that lacks letters.
#[derive(Default)]
pub struct Damage {
    /// The rest of the letters and known words, once both are there. `None`
    /// also for a language whose words Letter does not put back.
    pub(super) known: Option<(LostLetters, Arc<Vocabulary>)>,
    /// Its texts with their words, by the text that came. A part of a text is
    /// added when it is first shown, and not worked out for each frame.
    pub(super) mended: RefCell<HashMap<String, Arc<Mended>>>,
    /// Words that were put back.
    pub(super) count: usize,
    /// Words are still being looked for.
    pub(super) is_looking: bool,
    /// The user wants to see what came.
    pub(super) is_as_sent: bool,
}

impl Restorations {
    pub fn damage(&self, message: MessageId) -> Option<&Damage> {
        match &self.seen.get(&message)?.state {
            State::Damaged(damage) => Some(damage),
            State::Looking | State::Intact => None,
        }
    }

    /// Whether it is known to have all its letters.
    pub(super) fn is_intact(&self, message: MessageId) -> bool {
        let seen = self.seen.get(&message);
        seen.is_some_and(|seen| matches!(seen.state, State::Intact))
    }

    /// Whether nobody can say yet if it has all its letters.
    pub(super) fn is_unknown(&self, message: MessageId) -> bool {
        let seen = self.seen.get(&message);
        seen.is_none_or(|seen| matches!(seen.state, State::Looking))
    }

    /// Whether more may be known in a moment.
    pub fn is_looking(&self, message: MessageId) -> bool {
        self.seen
            .get(&message)
            .is_some_and(|seen| match &seen.state {
                State::Looking => true,
                State::Intact => false,
                State::Damaged(damage) => damage.is_looking,
            })
    }

    /// A text of a mail with the words that were put back, when they are to
    /// be shown now and differ from it.
    pub fn mended(&self, message: MessageId, text: &str) -> Option<Arc<Mended>> {
        let damage = self.damage(message)?;
        if damage.is_as_sent || damage.count == 0 {
            return None;
        }
        let known = damage.mended.borrow().get(text).cloned();
        let mended = known.or_else(|| {
            let (letters, words) = damage.known.as_ref()?;
            let mended = Arc::new(letters.restore(text, words));
            let mut all = damage.mended.borrow_mut();
            all.insert(text.to_owned(), mended.clone());
            Some(mended)
        });
        mended.filter(|mended| mended.count() > 0)
    }

    /// The best that can be made of a text for a translator, who cannot do
    /// anything with half a word.
    pub fn for_translator(&self, message: MessageId, text: &str) -> Option<Mended> {
        let (letters, words) = self.damage(message)?.known.as_ref()?;
        Some(letters.guess(text, words))
    }

    /// Shows no guess in the sentences that the translator left as written.
    pub fn as_translated(
        &self,
        message: MessageId,
        text: &str,
        translated: Translated,
    ) -> Translated {
        let known = self.damage(message).and_then(|it| it.known.as_ref());
        let Some((letters, words)) = known.filter(|_| translated.kept > 0) else {
            return translated;
        };
        let honest = letters.take_back(text, words, &translated.text);
        let links = translated.links.iter();
        Translated {
            links: links
                .map(|link| link.as_ref().map(|link| honest.range(link)))
                .collect(),
            text: honest.text,
            ..translated
        }
    }
}

/// A text with the letters that were put back.
pub fn with_words(text: &Alternative, mended: &Mended) -> Alternative {
    let sections = text.sections.iter().map(|section| Section {
        kind: section.kind,
        start: mended.place(section.start),
        end: mended.place(section.end),
    });
    Alternative {
        sections: sections.collect(),
        text: mended.text.clone(),
        ..text.clone()
    }
}
