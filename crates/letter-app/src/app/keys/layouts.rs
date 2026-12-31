//! Names of keys that differ between keyboard layouts.
//!
//! Linux and macOS tell a letter by its Latin name on every layout. Windows is
//! expected to, which was never measured; there the Cyrillic and Greek names are
//! bound too, and in every test, because a name that means nothing ends Letter
//! at its start.

use gpui::{Action, App, KeyBinding};

use super::LETTERS;
use crate::{
    shared::keys::main_key,
    workspace::{self, KEY_CONTEXT},
};

pub fn binding(keys: &str, action: Box<dyn Action>, cx: &App) -> KeyBinding {
    let predicate = gpui::KeyBindingContextPredicate::parse(LETTERS)
        .expect("the predicate is a constant that parses");
    KeyBinding::load(keys, action, Some(predicate.into()), false, None, cx)
        .expect("the names of the keys are constants")
}

/// The same, also by the names of other layouts where they are needed. The
/// Latin one goes last, because menus name it.
pub fn with_twins(keys: &str, action: Box<dyn Action>, cx: &App) -> Vec<KeyBinding> {
    let mut names = vec![keys.to_owned()];
    if cfg!(any(windows, test)) {
        names.splice(0..0, rows(cx).iter().map(|row| twin(keys, row)));
    }
    let bind = |name: String| binding(&name, action.boxed_clone(), cx);
    names.into_iter().map(bind).collect()
}

/// Only names that the plain ones do not cover. They go first.
pub fn bind_keys(cx: &mut App) {
    #[cfg(any(windows, test))]
    bind_twins(cx);
    let context = Some(KEY_CONTEXT);
    // Digits need Shift on a Czech or Slovak keyboard, and the keys bear these
    // letters.
    cx.bind_keys([
        KeyBinding::new(main_key!("ě"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("Ě"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("ľ"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("Ľ"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("š"), workspace::ShowMessenger, context),
        KeyBinding::new(main_key!("Š"), workspace::ShowMessenger, context),
    ]);
    // Other keyboards have these signs elsewhere: the plus of the number pad,
    // which people zoom with.
    let layout = cx.keyboard_layout().name().to_lowercase();
    if is_one_of(&layout, "cz", &["czech", "čeština", "česk"])
        || is_one_of(&layout, "sk", &["slovak", "slovenčina", "slovensk"])
    {
        cx.bind_keys([KeyBinding::new(main_key!("+"), workspace::ShowNow, context)]);
    }
    if is_one_of(&layout, "lt", &["lithuanian", "lietuvi"]) {
        cx.bind_keys([
            KeyBinding::new(main_key!("ą"), workspace::ShowNow, context),
            KeyBinding::new(main_key!("č"), workspace::ShowMail, context),
            KeyBinding::new(main_key!("ę"), workspace::ShowMessenger, context),
        ]);
    }
    if is_one_of(&layout, "fr", &["french", "français", "belgian", "belge"]) {
        cx.bind_keys([
            KeyBinding::new(main_key!("&"), workspace::ShowNow, context),
            KeyBinding::new(main_key!("é"), workspace::ShowMail, context),
            KeyBinding::new(main_key!("\""), workspace::ShowMessenger, context),
        ]);
    }
}

/// Linux names a layout by its code or in English, the other systems in their
/// own language. `layout` is in lower case.
fn is_one_of(layout: &str, code: &str, names: &[&str]) -> bool {
    let is_coded = layout.strip_prefix(code);
    let is_coded = is_coded.is_some_and(|rest| !rest.starts_with(char::is_alphabetic));
    is_coded || names.iter().any(|name| layout.contains(name))
}

#[cfg(any(windows, test))]
fn bind_twins(cx: &mut App) {
    for row in rows(cx) {
        let twins = super::letters!(|keys: &str, action| binding(&twin(keys, row), action, cx));
        cx.bind_keys(twins);
    }
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(main_key!("б"), workspace::ShowSettings, context),
        KeyBinding::new(main_key!("Б"), workspace::ShowSettings, context),
    ]);
}

/// What the keys bear that are Latin letters elsewhere, in this order.
const LATIN: &str = "qwertyuiopasdfghjklzxcvbnm";
const RUSSIAN: &str = "йцукенгшщзфывапролдячсмить";
const UKRAINIAN: &str = "йцукенгшщзфівапролдячсмить";
const BULGARIAN: &str = ",уеишщксдзьяаожгтнвюйъэфхп";
const GREEK: &str = ";ςερτυθιοπασδφγηξκλζχψωβνμ";

/// The rows of other keyboards that a letter may come from.
fn rows(cx: &App) -> &'static [&'static str] {
    // Bulgarian and Russian have the same letters on different keys.
    let is_bulgarian = cx.keyboard_layout().id().to_lowercase().ends_with("0402");
    if is_bulgarian {
        &[BULGARIAN, GREEK]
    } else {
        &[RUSSIAN, UKRAINIAN, GREEK]
    }
}

/// Whether a key is this one on a Latin, Russian, Ukrainian or Greek keyboard.
pub fn is_key(key: &str, latin: &str) -> bool {
    let rows = [RUSSIAN, UKRAINIAN, GREEK];
    key == latin || rows.iter().any(|row| twin(latin, row) == key)
}

/// The same on a Bulgarian one as well, where the letter of a key is the one of
/// another key in Russia. Only for what does no harm on either.
pub fn may_be_key(key: &str, latin: &str) -> bool {
    is_key(key, latin) || twin(latin, BULGARIAN) == key
}

/// The same keys as another keyboard names them: "к" for "r", "shift-с" for
/// "shift-c". Never capitals, which Caps Lock alone would hit.
fn twin(keys: &str, row: &str) -> String {
    let twins = keys.split(' ').map(|stroke| {
        let key = stroke.rfind('-').map_or(0, |hyphen| hyphen + 1);
        let (modifiers, key) = stroke.split_at(key);
        format!("{modifiers}{}", twin_of_key(key, row))
    });
    twins.collect::<Vec<_>>().join(" ")
}

/// A key with a longer name, such as "enter", is the same everywhere.
fn twin_of_key<'a>(key: &'a str, row: &'a str) -> &'a str {
    let index = LATIN
        .char_indices()
        .position(|(at, _)| &LATIN[at..=at] == key);
    let twin = index.and_then(|index| row.char_indices().nth(index));
    twin.map_or(key, |(at, letter)| &row[at..at + letter.len_utf8()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_has_its_place_on_another_keyboard() {
        assert_eq!(twin("r", RUSSIAN), "к");
        assert_eq!(twin("g n", RUSSIAN), "п т");
        assert_eq!(twin("s", RUSSIAN), "ы");
        assert_eq!(twin("g s", UKRAINIAN), "п і");
        assert_eq!(twin("g s", GREEK), "γ σ");
        assert_eq!(twin("g m", GREEK), "γ μ");
        assert_eq!(twin("r", BULGARIAN), "и");
        assert_eq!(twin("g m", BULGARIAN), "ж п");
        assert_eq!(twin("shift-c", RUSSIAN), "shift-с");
        assert_eq!(twin("ctrl-enter", RUSSIAN), "ctrl-enter");
    }

    #[test]
    fn a_key_is_known_by_the_name_of_every_keyboard() {
        for name in ["g", "п", "γ"] {
            assert!(is_key(name, "g"), "{name}");
        }
        assert!(may_be_key("ж", "g") && !is_key("ж", "g"));
        assert!(!may_be_key("k", "g"));
    }

    #[test]
    fn a_layout_is_known_by_its_code_or_name() {
        let is_czech = |name| is_one_of(name, "cz", &["czech", "čeština"]);
        assert!(is_czech("czech (qwerty)"));
        assert!(is_czech("čeština"));
        assert!(is_czech("cz(qwerty)"));
        assert!(!is_czech("german"));
        assert!(!is_czech("czar"));
    }
}
