//! Which language a mail is in, which the user reads, and what they are called.

use letter_attention::{Heard, Language, WordRules};
use letter_language::{Language as Spoken, system_language};
use letter_mail::{MailStore, MessageId};
use letter_settings::ReadingSettings;
use rust_i18n::t;

/// Without the script or the country, which the models do not know.
pub fn code_of(language: Spoken) -> String {
    let tag = language.tag();
    tag.split('-').next().unwrap_or(tag).to_owned()
}

/// As its speakers call it, so that it is found in a list by who reads no
/// other. A code that nobody knows stays a code.
pub fn own_name(code: &str) -> String {
    Spoken::from_tag(code).map_or_else(|| code.to_owned(), |known| known.name().to_owned())
}

/// "Czech" in a sentence: `in`, `from` and `into` need forms of their own in
/// many languages.
pub fn name_in(form: &str, code: &str) -> String {
    let key = format!("translation.{form}.{code}");
    let name = t!(key.as_str()).into_owned();
    // A language that got its models before its name.
    if name.ends_with(&key) {
        own_name(code)
    } else {
        name
    }
}

/// The language that mail is translated into.
pub fn target(settings: &ReadingSettings) -> String {
    let chosen = settings.translate_to.clone();
    chosen.unwrap_or_else(|| code_of(Spoken::current()))
}

/// What the user reads without help.
pub fn read_by_user(settings: &ReadingSettings) -> Vec<String> {
    if !settings.reads.is_empty() {
        return settings.reads.clone();
    }
    let mut languages = vec![code_of(Spoken::current())];
    let system = code_of(system_language());
    if !languages.contains(&system) {
        languages.push(system);
    }
    languages
}

/// Bosnian, Croatian and Serbian share most of their words, so that a short
/// mail in one of them is often taken for another.
pub fn has_double(code: &str) -> bool {
    ["bs", "hr", "sr"].contains(&code)
}

pub fn wants_offer(settings: &ReadingSettings, code: &str) -> bool {
    !read_by_user(settings).iter().any(|known| known == code)
        && !settings.never_offer.iter().any(|never| never == code)
        && target(settings) != code
}

/// Blocks on the store. Always judges the words of the sender.
pub fn hear(store: &MailStore, rules: &WordRules, id: MessageId) -> Option<String> {
    let content = store.content(id).inspect_err(|error| {
        tracing::warn!(%error, "the language of a mail cannot be read");
    });
    let heard = rules.hear(&content.ok()?);
    sure(&heard).map(|language| language.code().to_owned())
}

/// Only what can be said with some certainty: a wrong offer above each short
/// mail would be worse than none.
fn sure(heard: &Heard) -> Option<Language> {
    let only = match heard.likely.as_slice() {
        [only] if !heard.is_foreign => Some(*only),
        _ => None,
    };
    heard.language.or(heard.nearly).or(only)
}
