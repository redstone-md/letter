use gpui::{Action, App};

use crate::app::keys;

/// Binds letters that act where nothing is written and no sheet is open: "x",
/// or "g j". Every keyboard layout finds them.
pub fn bind_letters<const N: usize>(letters: [(&str, Box<dyn Action>); N], cx: &mut App) {
    let bindings = letters
        .into_iter()
        .flat_map(|(letter, action)| keys::with_twins(letter, action, cx))
        .collect::<Vec<_>>();
    cx.bind_keys(bindings);
}
