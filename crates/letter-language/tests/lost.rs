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
        "Prosz? o op?acenie, wys?ali?my ksi??k?.",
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
        // Who wrote these letters could write all of them.
        "Ahoj, přijdeš?ano nebo ne?musím to vědět.Kdy?kde?S kým?ozvi se",
        "¿Vienes?si no,avisa.¿Cuando?manana?no se.¿Que hora?da igual",
        "Где?когда?зачем?почему?",
        "let a = b?c:d; let e = f?g:h; x?y:z",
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
    let kept = "Pan Dvo?ák: kód P?-12?7, 1?250 K?, https://a.example/zbo?í, zbo?í@a.example. \
        Heslo k wifi: zbo?í-v?dy";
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

#[test]
fn a_word_that_may_be_another_one_stays_as_it_came() {
    let mut known = czech();
    for _ in 0..30 {
        known.learn("Schůzka je Čt večer, přijďte prosím včas.");
    }
    known.learn("Zboží neseš ty, neseš i účet.");
    // "Út" is as good as "Čt", because this alphabet has no capitals.
    let kept = "Sch?zka je ?t 5. 1., vezm?te si tu?ku. Kdo nese? já ne. P?ijde ka?d?.";
    let letters = LostLetters::of(kept, "cs").expect("a damaged mail");
    let mended = letters.restore(kept, &known).text;
    assert!(mended.starts_with("Schůzka je ?t 5. 1."), "{mended}");
    assert!(mended.contains("Kdo nese? já ne."), "{mended}");
}

#[test]
fn the_damaged_words_of_a_quotation_are_found_below_an_answer() {
    let text = format!("Díky, příště přijďte dříve, ať nečekáme. Měl bych čas.\n> {DAMAGED}");
    let letters = LostLetters::of(&text, "cs").expect("a damaged mail");
    let mended = letters.restore(&text, &czech()).text;
    assert!(mended.contains("> Dobrý den, potvrzujeme, "), "{mended}");
    assert!(mended.contains("zboží můžeme doručit"), "{mended}");
}

#[test]
fn every_word_that_was_put_back_is_told_from_the_others() {
    let letters = LostLetters::of(DAMAGED, "cs").expect("a damaged mail");
    let mended = letters.restore(DAMAGED, &czech());
    let words: Vec<_> = mended
        .words()
        .map(|(range, came)| (&mended.text[range], came))
        .collect();
    assert_eq!(words.len(), mended.count());
    assert!(words.contains(&("zboží", "zbo?í")), "{words:?}");
    assert!(
        words
            .iter()
            .all(|(now, came)| !now.contains('?') && came.contains('?'))
    );
}
