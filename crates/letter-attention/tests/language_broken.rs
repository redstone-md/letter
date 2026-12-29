//! Packs with a mistake in them, and packs that many threads ask for at once.

mod language_support;

use std::{fs, path::Path, sync::Arc, thread};

use language_support::{evidence, plain, read};
use letter_attention::{Language, LanguageRules, Packs, TextFacts, WordRules};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/words");
const ENGLISH: &str = "Hello, thank you for the call this morning. The notes are attached \
    and the next meeting takes place in our office as usual.";
const CZECH: &str = "Dobrý den, děkuji za dnešní ranní hovor. Poznámky jsou v příloze a příští \
    schůzka se koná jako obvykle v naší kanceláři.";
const BLOCKED: &str = "Váš server bude v pátek zablokován, pokud nezaplatíte.";

fn ask(rules: &WordRules, text: &str) -> TextFacts {
    rules.read(&evidence(plain("Info", text)), &[])
}

/// The packs of the program, with one file of one language changed.
fn with_mistake(code: &str, name: &str, change: impl Fn(String) -> String) -> WordRules {
    let folder = tempfile::tempdir().expect("a folder");
    for (language, _) in Packs::shared().heads() {
        let own = folder.path().join(language.code());
        fs::create_dir(&own).expect("a folder");
        for file in ["language.toml", "words.toml"] {
            let source = Path::new(FOLDER).join(language.code()).join(file);
            let text = fs::read_to_string(source).expect("a pack");
            let is_wanted = (language.code(), file) == (code, name);
            let text = if is_wanted { change(text) } else { text };
            fs::write(own.join(file), text).expect("a written file");
        }
    }
    WordRules::with_packs(Arc::new(Packs::from_folder(folder.path()).0))
}

/// An unknown word in the file may be the one that names a loss.
#[test]
fn a_pack_with_a_mistake_is_not_trusted() {
    let unknown_set = |text: String| text.replacen("legal = [", "legal = [\"{nobody}\",", 1);
    let no_toml = |text: String| text + "\noops = [";
    let mixed = format!("{ENGLISH} {BLOCKED}");
    assert_eq!(read(plain("Info", CZECH)).language, Some(Language::Czech));
    assert_eq!(
        read(plain("Info", &mixed)).language,
        Some(Language::English)
    );
    for rules in [
        with_mistake("cs", "words.toml", unknown_set),
        with_mistake("cs", "words.toml", no_toml),
    ] {
        assert_eq!(ask(&rules, ENGLISH).language, Some(Language::English));
        assert_eq!(ask(&rules, CZECH).language, None);
        assert_eq!(ask(&rules, &mixed).language, None);
    }
    // Every mail is read with the English words.
    let rules = with_mistake("en", "words.toml", no_toml);
    assert_eq!(ask(&rules, CZECH).language, None);
    // German is heard no more, so nobody knows whether a line is German.
    let rules = with_mistake("de", "language.toml", no_toml);
    assert_eq!(ask(&rules, ENGLISH).language, None);
}

#[test]
fn threads_that_need_the_same_packs_first_read_alike() {
    let (packs, mistakes) = Packs::from_folder(FOLDER.as_ref());
    assert!(mistakes.is_empty(), "{mistakes:?}");
    let rules = WordRules::with_packs(Arc::new(packs));
    let texts = [
        ENGLISH,
        CZECH,
        BLOCKED,
        "Vaše faktura je po splatnosti, zaplaťte ji prosím do 14. ledna 2027.",
        "Рахунок прострочено, сплатіть його до 14 січня 2027 року.",
        "Votre compte sera suspendu le 14 janvier 2027 faute de paiement.",
    ];
    let expected = texts.map(|text| read(plain("Info", text)));
    thread::scope(|scope| {
        for first in 0..8 {
            let (rules, texts, expected) = (&rules, &texts, &expected);
            scope.spawn(move || {
                for index in (0..texts.len()).map(|index| (index + first) % texts.len()) {
                    assert_eq!(
                        ask(rules, texts[index]),
                        expected[index],
                        "{}",
                        texts[index]
                    );
                }
            });
        }
    });
}
