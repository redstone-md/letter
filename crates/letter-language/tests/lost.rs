//! Mail that came with question marks in the place of its letters.

use letter_language::{LostLetters, Vocabulary, lacks_letters};

/// As a program writes it that has only the Chinese alphabet.
const DAMAGED: &str = "Dobrý den, potvrzujeme, ?e va?e objednávka je p?ipravena. \
    ?ást zbo?í m??eme doru?it ve ?tvrtek. P?ijde?? Ano, p?ijdu.";

fn czech() -> Vocabulary {
    let mut known = Vocabulary::of("cs").expect("a known language");
    for _ in 0..3 {
        known.learn("Vaše objednávka je připravena, zboží můžeme doručit. Část přijde dříve.");
    }
    known
}

#[test]
fn a_damaged_mail_is_told_from_an_intact_one() {
    let damaged = [
        DAMAGED,
        "Pros?m uhra?te fakt?ru, spr?vne.",
        "Prosz? o op?acenie, wys?aliśmy ksi??k?.",
        "K?szönjük, hogy v?s?rolt n?lunk.",
        "V? mul?umim pentru pl?t?, re?eta e gata.",
        "Sipari?iniz haz?r, te?ekkürler, g?nderildi.",
        "Ji\u{fffd}í, u\u{fffd} to m\u{fffd}m p\u{fffd}ipravené.",
    ];
    for text in damaged {
        assert!(lacks_letters(text), "{text}");
    }
    let intact = [
        "Přijdeš? Ano. Opravdu? Nevím?Asi ano. Tak kdy??",
        "https://shop.example/?a=1&b?c=d/x?y?z?w",
        "Really?Certainly.",
        "",
    ];
    for text in intact {
        assert!(!lacks_letters(text), "{text}");
    }
}

#[test]
fn only_sure_words_come_back() {
    let letters = LostLetters::of(DAMAGED, "cs").expect("a damaged mail");
    assert!(letters.is_sure());
    let mended = letters.restore(DAMAGED, &czech());

    assert!(
        mended
            .text
            .contains("vaše objednávka je připravena. Část zboží můžeme doručit")
    );
    // Letter knows no word that fits, or the sign may end the sentence.
    assert!(mended.text.contains("P?ijde?? Ano"), "{}", mended.text);
    let old = DAMAGED.find("P?ijde??").expect("the place");
    assert!(mended.text[mended.place(old)..].starts_with("P?ijde??"));
}

#[test]
fn names_sums_codes_and_addresses_stay_as_they_came() {
    let kept = "Pan Dvo?ák: kód P?-12?7, 1?250 K?, https://a.example/zbo?í, zbo?í@a.example.";
    let text = format!("{DAMAGED}\n{kept}");
    let letters = LostLetters::of(&text, "cs").expect("a damaged mail");
    let mut known = czech();
    for _ in 0..3 {
        known.learn("Pan Dvořák má zboží, Dvořák čeká.");
    }
    assert!(letters.restore(&text, &known).text.ends_with(kept));
}

#[test]
fn a_mail_that_kept_no_letter_is_not_filled_in() {
    let text = "Dobr? den, va?e zbo?? je p?ipraveno, m??ete p?ijet.";
    let letters = LostLetters::of(text, "cs").expect("a damaged mail");
    assert!(!letters.is_sure());
    // A translator still gets whole words.
    let whole = letters.guess(text, &czech()).text;
    assert!(
        whole.contains("vaše zboží je připraveno, můžete přijet."),
        "{whole}"
    );
    // What a translator left alone is no place for a guess.
    let left = letters.take_back(text, &czech(), "Hello, můžete přijet.");
    assert_eq!(left.text, "Hello, můžete p?ijet.");
}
