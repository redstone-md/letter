//! All packs. Each one is prepared when the first mail needs it, so a language
//! that nobody writes in costs neither time nor memory.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

use thiserror::Error;

use super::{
    check::{Mistake, check},
    head::{Head, Trust},
    pack::{Pack, PackError},
};
use crate::model::language::{Language, with_languages};

const COUNT: usize = Language::ALL.len();

static SHARED: LazyLock<Arc<Packs>> = LazyLock::new(|| {
    let (packs, mistakes) = Packs::new(|language| {
        let (head, words) = embedded(language);
        Ok((head.to_owned(), words.into()))
    });
    for mistake in mistakes {
        tracing::error!(%mistake, "a part of the program is broken");
    }
    Arc::new(packs)
});

macro_rules! embed {
    ($($name:ident $code:literal),* $(,)?) => {
        /// The two files of a language that come with the program.
        fn embedded(language: Language) -> (&'static str, &'static str) {
            match language {
                $(Language::$name => (
                    include_str!(concat!("../../../words/", $code, "/language.toml")),
                    include_str!(concat!("../../../words/", $code, "/words.toml")),
                )),*
            }
        }
    };
}
with_languages!(embed);

/// A mistake in the files of a language.
#[derive(Debug, Error)]
pub enum PacksError {
    #[error("{path}: {reason}")]
    File { path: PathBuf, reason: io::Error },
    #[error("{0}/language.toml: {1}")]
    Head(&'static str, toml::de::Error),
    #[error("{0}/words.toml: {1}")]
    Words(&'static str, PackError),
    #[error("{0}: {1}")]
    Content(&'static str, Mistake),
}

#[derive(Debug)]
pub struct Packs {
    languages: Vec<Entry>,
    /// Every language can be heard. Without one of them nobody can say that a
    /// mail has no sentence in it.
    is_complete: bool,
}

/// The compiled words. They need much more room than their text.
#[derive(Debug, Default)]
enum Slot {
    #[default]
    Resting,
    Broken,
    Ready(Arc<Pack>),
}

#[derive(Debug)]
struct Entry {
    language: Language,
    /// `None` when the file is broken: the language is then unknown.
    head: Option<Arc<Head>>,
    words: std::borrow::Cow<'static, str>,
    pack: Mutex<Slot>,
}

impl Packs {
    /// The packs that come with the program.
    pub fn shared() -> Arc<Self> {
        Arc::clone(&SHARED)
    }

    /// Reads the packs from a folder with one folder for each language, as
    /// their authors keep them. What cannot be read is returned beside them.
    pub fn from_folder(folder: &Path) -> (Self, Vec<PacksError>) {
        let read = |path: PathBuf| match fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(reason) => Err(PacksError::File { path, reason }),
        };
        Self::new(|language| {
            let own = folder.join(language.code());
            Ok((
                read(own.join("language.toml"))?,
                read(own.join("words.toml"))?.into(),
            ))
        })
    }

    /// Everything wrong with the files of a language that could be read.
    pub fn mistakes(&self, language: Language) -> Vec<PacksError> {
        let entry = self.languages.get(language as usize);
        let Some((entry, head)) = entry.and_then(|entry| Some((entry, entry.head.as_ref()?)))
        else {
            return Vec::new();
        };
        let code = language.code();
        match Pack::read(&entry.words) {
            Ok(file) => {
                let phrases = Pack::new(language, Arc::clone(head), &file).1.into_iter();
                let content = check(language, head, &file).into_iter();
                phrases
                    .map(|mistake| PacksError::Words(code, mistake))
                    .chain(content.map(|mistake| PacksError::Content(code, mistake)))
                    .collect()
            }
            Err(mistake) => vec![PacksError::Words(code, mistake)],
        }
    }

    fn new(
        read: impl Fn(Language) -> Result<(String, std::borrow::Cow<'static, str>), PacksError>,
    ) -> (Self, Vec<PacksError>) {
        let mut mistakes = Vec::new();
        let mut languages = Vec::with_capacity(COUNT);
        for language in Language::ALL {
            let files = read(language).and_then(|(head, words)| {
                let head: Head = toml::from_str(&head)
                    .map_err(|reason| PacksError::Head(language.code(), reason))?;
                Ok((Arc::new(head), words))
            });
            let (head, words) = match files {
                Ok((head, words)) => (Some(head), words),
                Err(mistake) => {
                    mistakes.push(mistake);
                    (None, "".into())
                }
            };
            languages.push(Entry {
                language,
                head,
                words,
                pack: Mutex::new(Slot::Resting),
            });
        }
        let packs = Self {
            languages,
            is_complete: mistakes.is_empty(),
        };
        (packs, mistakes)
    }

    pub fn head(&self, language: Language) -> Option<&Arc<Head>> {
        self.languages.get(language as usize)?.head.as_ref()
    }

    pub fn heads(&self) -> impl Iterator<Item = (Language, &Head)> {
        self.languages
            .iter()
            .filter_map(|entry| Some((entry.language, entry.head.as_deref()?)))
    }

    /// Whether mail in this language may pass as ordinary.
    pub fn is_trusted(&self, language: Language) -> bool {
        self.has(language, Trust::Full)
    }

    /// Whether the pack of this language is trusted at least so far.
    pub fn has(&self, language: Language, least: Trust) -> bool {
        let head = self.head(language);
        self.is_complete && head.is_some_and(|head| head.trust >= least)
    }

    /// The pack of a language, made ready at the first call.
    pub fn get(&self, language: Language) -> Option<Arc<Pack>> {
        let entry = self.languages.get(language as usize)?;
        let mut slot = entry.pack.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*slot, Slot::Resting) {
            let (pack, mistakes) = compile(language, entry.head.as_ref()?, &entry.words);
            for mistake in mistakes {
                tracing::error!(language = language.code(), %mistake, "a word list is broken");
            }
            *slot = pack.map_or(Slot::Broken, |pack| Slot::Ready(Arc::new(pack)));
        }
        match &*slot {
            Slot::Ready(pack) => Some(Arc::clone(pack)),
            Slot::Resting | Slot::Broken => None,
        }
    }

    /// Lets go of all ready packs. The next mail makes its own ready again.
    pub fn rest(&self) {
        for entry in &self.languages {
            let mut slot = entry.pack.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(*slot, Slot::Ready(_)) {
                *slot = Slot::Resting;
            }
        }
    }

    /// The languages whose packs are ready.
    pub fn in_use(&self) -> Vec<Language> {
        let is_ready = |entry: &&Entry| {
            let slot = entry.pack.lock().unwrap_or_else(PoisonError::into_inner);
            matches!(*slot, Slot::Ready(_))
        };
        let ready = self.languages.iter().filter(is_ready);
        ready.map(|entry| entry.language).collect()
    }
}

fn compile(language: Language, head: &Arc<Head>, words: &str) -> (Option<Pack>, Vec<PackError>) {
    match Pack::read(words) {
        Ok(file) => {
            let (pack, mistakes) = Pack::new(language, Arc::clone(head), &file);
            (Some(pack), mistakes)
        }
        Err(mistake) => (None, vec![mistake]),
    }
}
