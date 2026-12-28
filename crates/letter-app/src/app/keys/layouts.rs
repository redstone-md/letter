//! Names of keys that differ between keyboard layouts.
//!
//! Linux and macOS tell a letter by its Latin name on every layout. Windows is
//! expected to, which was never measured; there the Cyrillic names are bound
//! too.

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
    if cfg!(windows) {
        names.splice(0..0, [twin(keys, false), twin(keys, true)]);
    }
    let bind = |name: String| binding(&name, action.boxed_clone(), cx);
    names.into_iter().map(bind).collect()
}

/// Only names that the plain ones do not cover. They go first.
pub fn bind_keys(cx: &mut App) {
    #[cfg(windows)]
    bind_cyrillic(cx);
    let context = Some(KEY_CONTEXT);
    // Digits need Shift on a Czech keyboard, and the keys bear these letters.
    cx.bind_keys([
        KeyBinding::new(main_key!("ě"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("Ě"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("š"), workspace::ShowMessenger, context),
        KeyBinding::new(main_key!("Š"), workspace::ShowMessenger, context),
    ]);
    // Elsewhere this is the plus of the number pad, which people zoom with.
    if is_czech(cx.keyboard_layout().name()) {
        cx.bind_keys([KeyBinding::new(main_key!("+"), workspace::ShowNow, context)]);
    }
}

fn is_czech(layout: &str) -> bool {
    let layout = layout.to_lowercase();
    layout.starts_with("cz") || layout.contains("čeština") || layout.contains("česk")
}

#[cfg(windows)]
fn bind_cyrillic(cx: &mut App) {
    for ukrainian in [false, true] {
        let twins =
            super::letters!(|keys: &str, action| { binding(&twin(keys, ukrainian), action, cx) });
        cx.bind_keys(twins);
    }
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(main_key!("б"), workspace::ShowSettings, context),
        KeyBinding::new(main_key!("Б"), workspace::ShowSettings, context),
    ]);
}

/// The same keys as a Russian or Ukrainian keyboard names them: "к" for "r".
/// Never capitals, which Caps Lock alone would hit.
fn twin(keys: &str, ukrainian: bool) -> String {
    const LATIN: &str = "qwertyuiopasdfghjklzxcvbnm";
    const CYRILLIC: &str = "йцукенгшщзфывапролдячсмить";
    let twin = |letter: char| match letter {
        's' if ukrainian => 'і',
        _ => {
            let index = LATIN.chars().position(|known| known == letter);
            index
                .and_then(|index| CYRILLIC.chars().nth(index))
                .unwrap_or(letter)
        }
    };
    keys.chars().map(twin).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_has_its_place_on_a_cyrillic_keyboard() {
        assert_eq!(twin("r", false), "к");
        assert_eq!(twin("g n", false), "п т");
        assert_eq!(twin("s", false), "ы");
        assert_eq!(twin("g s", true), "п і");
    }

    #[test]
    fn only_a_czech_keyboard_has_plus_for_one() {
        assert!(is_czech("Czech (QWERTY)"));
        assert!(is_czech("Čeština"));
        assert!(!is_czech("German"));
        assert!(!is_czech("Russian"));
    }
}
