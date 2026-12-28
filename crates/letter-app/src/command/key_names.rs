//! How keys are written for people.

use gpui::{KeyBinding, Keystroke, Modifiers};

use rust_i18n::t;

use crate::shared::keys::shortcut;

/// `Ctrl+K`, or `G N` for one key after the other.
pub fn key_name(binding: &KeyBinding) -> String {
    let strokes = binding.keystrokes().iter();
    let names = strokes.map(|stroke| stroke_name(stroke.inner()));
    names.collect::<Vec<_>>().join(" ")
}

fn stroke_name(stroke: &Keystroke) -> String {
    let key = match stroke.key.as_str() {
        "enter" => "Enter".to_owned(),
        "escape" => "Esc".to_owned(),
        "delete" => "Del".to_owned(),
        "tab" => "Tab".to_owned(),
        "up" => "↑".to_owned(),
        "down" => "↓".to_owned(),
        "home" => "Home".to_owned(),
        "end" => "End".to_owned(),
        "pageup" => "Page Up".to_owned(),
        "pagedown" => "Page Down".to_owned(),
        "space" => t!("command.space").into_owned(),
        key => key.to_uppercase(),
    };
    let Modifiers {
        control,
        alt,
        shift,
        platform,
        ..
    } = stroke.modifiers;
    let mut name = String::new();
    for (is_held, sign) in [(alt, "Alt+"), (shift, "Shift+")] {
        if is_held {
            name.push_str(sign);
        }
    }
    name.push_str(&key);
    if control || platform {
        shortcut(&name)
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_written_as_people_read_them() {
        let name = |keys| stroke_name(&Keystroke::parse(keys).expect("a key"));
        assert_eq!(name("escape"), "Esc");
        assert_eq!(name("d"), "D");
        assert_eq!(name("f1"), "F1");
        assert_eq!(name("shift-tab"), "Shift+Tab");
        assert_eq!(name("pagedown"), "Page Down");
        assert_eq!(name(crate::shared::keys::main_key!("k")), shortcut("K"));
    }
}
