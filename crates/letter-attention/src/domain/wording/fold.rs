//! Letters without their capitals, as `(?i)` compares them.

/// The small letter that stands for all its forms. A capital that becomes two
/// letters has none, like "İ".
pub(super) fn fold(sign: char) -> char {
    match sign {
        'A'..='Z' => sign.to_ascii_lowercase(),
        '\0'..='\u{7f}' | 'а'..='я' | 'ß'..='ö' | 'ø'..='ÿ' => sign,
        'А'..='Я' => char::from_u32(sign as u32 + 32).unwrap_or(sign),
        // Other forms of the same letter that are small themselves.
        'ſ' => 's',
        'ς' => 'σ',
        'ϐ' => 'β',
        'ϑ' | 'ϴ' => 'θ',
        'ϕ' => 'φ',
        'ϖ' => 'π',
        'ϰ' => 'κ',
        'ϱ' => 'ρ',
        'ϵ' => 'ε',
        'µ' => 'μ',
        '\u{345}' | '\u{1fbe}' => 'ι',
        'ẛ' => 'ṡ',
        'ΐ' => 'ΐ',
        'ΰ' => 'ΰ',
        'ᲀ' => 'в',
        'ᲁ' => 'д',
        'ᲂ' => 'о',
        'ᲃ' => 'с',
        'ᲄ' | 'ᲅ' => 'т',
        'ᲆ' => 'ъ',
        'ᲇ' => 'ѣ',
        _ => {
            let mut small = sign.to_lowercase();
            match (small.next(), small.next()) {
                (Some(small), None) => small,
                _ => sign,
            }
        }
    }
}

/// A text in small letters, and where its bytes stand in the original.
pub(super) struct Folded {
    pub text: String,
    /// From this place in the folded text on, the original is so much longer.
    /// Hardly a letter changes its length.
    shifts: Vec<(usize, isize)>,
}

impl Folded {
    pub fn new(text: &str) -> Self {
        let mut folded = String::with_capacity(text.len());
        let (mut shifts, mut shift) = (Vec::new(), 0);
        let mut rest = text;
        while let Some(at) = rest.find(|sign: char| !sign.is_ascii()) {
            push_small(&mut folded, &rest[..at]);
            rest = &rest[at..];
            for sign in rest.chars().take_while(|sign| !sign.is_ascii()) {
                let small = fold(sign);
                folded.push(small);
                rest = &rest[sign.len_utf8()..];
                if small.len_utf8() != sign.len_utf8() {
                    shift += sign.len_utf8().cast_signed() - small.len_utf8().cast_signed();
                    shifts.push((folded.len(), shift));
                }
            }
        }
        push_small(&mut folded, rest);
        Self {
            text: folded,
            shifts,
        }
    }

    pub fn place(&self, at: usize) -> usize {
        let next = self.shifts.partition_point(|(from, _)| *from <= at);
        match next.checked_sub(1) {
            Some(last) => at.saturating_add_signed(self.shifts[last].1),
            None => at,
        }
    }
}

/// Adds letters of ASCII, which are compared many at once.
fn push_small(folded: &mut String, plain: &str) {
    let from = folded.len();
    folded.push_str(plain);
    folded[from..].make_ascii_lowercase();
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};

    use super::*;
    use crate::domain::wording::List;

    #[test]
    fn letters_are_equal_exactly_when_expressions_say_so() {
        let words = List::ALL.map(|list| list.words());
        let letters: BTreeSet<char> = words
            .iter()
            .flat_map(|words| words.iter().flat_map(|word| word.text.chars()))
            .collect();
        let mut found: BTreeMap<char, Vec<char>> = BTreeMap::new();
        for sign in '\0'..=char::MAX {
            found.entry(fold(sign)).or_default().push(sign);
        }
        for letter in letters {
            let mut forms = ClassUnicode::new([ClassUnicodeRange::new(letter, letter)]);
            forms.try_case_fold_simple().expect("the tables of letters");
            let forms = forms.iter().flat_map(|it| it.start()..=it.end());
            assert_eq!(found[&letter], forms.collect::<Vec<_>>(), "{letter}");
        }
    }
}
