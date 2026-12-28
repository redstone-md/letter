use gpui::{Action, App};

use super::ALL;
use crate::{app::keys, workspace::NoAction};

/// Binds letters that act where nothing is written and no sheet is open: "x",
/// or "g j". Every keyboard layout finds them.
pub fn bind_letters<const N: usize>(letters: [(&str, Box<dyn Action>); N], cx: &mut App) {
    let mut bindings = Vec::new();
    for (letter, action) in letters {
        // After G a letter only leads somewhere, and must not decide instead.
        if letter.chars().count() == 1 && !leads_somewhere(letter) {
            let nothing = Box::new(NoAction);
            bindings.extend(keys::with_twins(&format!("g {letter}"), nothing, cx));
        }
        bindings.extend(keys::with_twins(letter, action, cx));
    }
    cx.bind_keys(bindings);
}

fn leads_somewhere(letter: &str) -> bool {
    let mut places = ALL.iter().flat_map(|area| area.places());
    places.any(|(known, _)| known.eq_ignore_ascii_case(letter))
}
