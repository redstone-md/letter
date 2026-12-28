//! Latin spellings of Cyrillic names, as people write them in addresses.

use unicode_normalization::UnicodeNormalization;

/// Who reads the letters: English from Russian and from Ukrainian, Czech from
/// Russian and from Ukrainian.
const HABITS: usize = 4;
const ENGLISH_RUSSIAN: usize = 0;
const ENGLISH_UKRAINIAN: usize = 1;

/// An apostrophe within a word is often left out: O'Brien is obrien in his
/// address, and Дем'янчук is Demianchuk.
pub(super) fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | 'ʼ')
}

/// Up to two spellings for each habit. Empty for a word that is plain already.
pub(super) fn latin(word: &str) -> Vec<String> {
    let word: String = word.to_lowercase().nfc().collect();
    let mut spellings = Vec::new();
    if !word.chars().any(|c| letter(c).is_some()) {
        return spellings;
    }
    for habit in 0..HABITS {
        let spelling = spell(&word, habit);
        // Александр is Aleksandr and Alexandr.
        let with_x = spelling.replace("ks", "x");
        for spelling in [spelling, with_x] {
            if !spelling.is_empty() && !spellings.contains(&spelling) {
                spellings.push(spelling);
            }
        }
    }
    spellings
}

fn spell(word: &str, habit: usize) -> String {
    // Дмитрий is Dmitry rather than Dmitriy.
    let ending = ["ий", "ый"]
        .into_iter()
        .find_map(|ending| word.strip_suffix(ending))
        .filter(|stem| habit == ENGLISH_RUSSIAN && !stem.is_empty());
    let mut spelling = String::new();
    for (at, c) in ending.unwrap_or(word).char_indices() {
        let is_first = at == 0;
        match letter(c) {
            Some(_) if is_first && habit == ENGLISH_UKRAINIAN && initial(c).is_some() => {
                spelling.push_str(initial(c).unwrap_or_default());
            }
            Some(ways) => spelling.push_str(ways[habit]),
            None => spelling.push(c),
        }
    }
    if ending.is_some() {
        spelling.push('y');
    }
    spelling
}

/// At the beginning of a word the Ukrainian rules differ.
fn initial(c: char) -> Option<&'static str> {
    Some(match c {
        'є' => "ye",
        'ї' => "yi",
        'й' => "y",
        'ю' => "yu",
        'я' => "ya",
        _ => return None,
    })
}

fn letter(c: char) -> Option<[&'static str; HABITS]> {
    Some(match c {
        'г' => ["g", "h", "g", "h"],
        'є' => ["ye", "ie", "je", "je"],
        'ж' => ["zh", "zh", "z", "z"],
        'и' => ["i", "y", "i", "y"],
        'ї' => ["yi", "i", "ji", "ji"],
        'й' => ["y", "i", "j", "j"],
        'х' => ["kh", "kh", "ch", "ch"],
        'ц' => ["ts", "ts", "c", "c"],
        'ч' => ["ch", "ch", "c", "c"],
        'ш' => ["sh", "sh", "s", "s"],
        'щ' => ["shch", "shch", "sc", "sc"],
        'ю' => ["yu", "iu", "ju", "ju"],
        'я' => ["ya", "ia", "ja", "ja"],
        other => [plain(other)?; HABITS],
    })
}

/// Letters that everybody writes alike.
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'ґ' | 'ѓ' => "g",
        'д' => "d",
        'е' | 'ё' | 'э' => "e",
        'з' => "z",
        'і' => "i",
        'к' | 'ќ' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' | 'ў' => "u",
        'ф' => "f",
        'ъ' | 'ь' => "",
        other if is_apostrophe(other) => "",
        'ы' => "y",
        'ј' => "j",
        'љ' => "lj",
        'њ' => "nj",
        'ћ' => "c",
        'ђ' => "dj",
        'џ' => "dz",
        _ => return None,
    })
}
