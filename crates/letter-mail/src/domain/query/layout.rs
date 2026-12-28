//! Words that were typed with the wrong keyboard layout.

/// The same keys in each layout, one character for one character.
const ENGLISH: &str = "`qwertyuiop[]asdfghjkl;'zxcvbnm,.";
const RUSSIAN: &str = "ёйцукенгшщзхъфывапролджэячсмитьбю";
const UKRAINIAN: &str = "'йцукенгшщзхїфівапролджєячсмитьбю";
/// The upper row gives letters in Czech, and Y and Z change places.
const ENGLISH_ROW: &str = "1234567890yz[;";
const CZECH_ROW: &str = "+ěščřžýáíézyúů";

const PAIRS: [(&str, &str); 3] = [
    (ENGLISH, RUSSIAN),
    (ENGLISH, UKRAINIAN),
    (ENGLISH_ROW, CZECH_ROW),
];

/// The words as the same keys write them in other layouts. Words that are
/// `known` stay, because only the others can be a mistake.
pub(crate) fn other_layouts(words: &[String], known: &[bool]) -> Vec<Vec<String>> {
    let mut found: Vec<Vec<String>> = Vec::new();
    for (one, other) in PAIRS {
        for (typed, meant) in [(one, other), (other, one)] {
            let changed: Vec<String> = words
                .iter()
                .zip(known)
                .map(|(word, known)| match known {
                    true => word.clone(),
                    false => retype(word, typed, meant),
                })
                .collect();
            if changed != words && !found.contains(&changed) {
                found.push(changed);
            }
        }
    }
    found
}

/// What the same keys write in the other layouts, without a look at whether
/// anybody would write so.
pub fn retyped(text: &str) -> Vec<String> {
    let words = [text.to_owned()];
    let found = other_layouts(&words, &[false]).into_iter();
    found.flatten().collect()
}

fn retype(word: &str, typed: &str, meant: &str) -> String {
    let lower = word.to_lowercase();
    let changed = lower.chars().map(|sign| {
        typed
            .chars()
            .zip(meant.chars())
            .find(|(key, _)| *key == sign)
            .map_or(sign, |(_, meant)| meant)
    });
    let changed: String = changed.collect();
    if changed == lower {
        word.to_owned()
    } else {
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_a_counterpart() {
        for (one, other) in PAIRS {
            assert_eq!(one.chars().count(), other.chars().count(), "{one} {other}");
        }
    }
}
