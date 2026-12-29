//! Serbian in Latin letters. Every Cyrillic letter has one Latin spelling, so
//! nobody needs to translate it twice.

const LETTERS: [(char, &str); 30] = [
    ('а', "a"),
    ('б', "b"),
    ('в', "v"),
    ('г', "g"),
    ('д', "d"),
    ('ђ', "đ"),
    ('е', "e"),
    ('ж', "ž"),
    ('з', "z"),
    ('и', "i"),
    ('ј', "j"),
    ('к', "k"),
    ('л', "l"),
    ('љ', "lj"),
    ('м', "m"),
    ('н', "n"),
    ('њ', "nj"),
    ('о', "o"),
    ('п', "p"),
    ('р', "r"),
    ('с', "s"),
    ('т', "t"),
    ('ћ', "ć"),
    ('у', "u"),
    ('ф', "f"),
    ('х', "h"),
    ('ц', "c"),
    ('ч', "č"),
    ('џ', "dž"),
    ('ш', "š"),
];

pub fn from_cyrillic(text: &str) -> String {
    let mut latin = String::with_capacity(text.len());
    for sign in text.chars() {
        let Some(small) = sign.to_lowercase().next() else {
            continue;
        };
        match LETTERS.iter().find(|(letter, _)| *letter == small) {
            Some((_, spelling)) if small == sign => latin.push_str(spelling),
            Some((_, spelling)) => {
                let mut signs = spelling.chars();
                latin.extend(signs.next().into_iter().flat_map(char::to_uppercase));
                latin.push_str(signs.as_str());
            }
            None => latin.push(sign),
        }
    }
    latin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_change_and_places_stay() {
        let text = "Љубазно: %{count} џеп, Letter";
        assert_eq!(from_cyrillic(text), "Ljubazno: %{count} džep, Letter");
    }
}
