use std::ops::Range;

use async_trait::async_trait;
use letter_translate::{
    Engine, LanguagePair, Paragraph, Sentence, Translated, TranslationError, translate_paragraph,
};

/// Answers with what a function makes of the sentence, and says that each
/// range is where it was.
struct Fake<F> {
    answer: F,
    heard: Vec<String>,
}

#[async_trait]
impl<F: Fn(&str) -> String + Send> Engine for Fake<F> {
    async fn sentence(
        &mut self,
        text: &str,
        ranges: &[Range<usize>],
    ) -> Result<Sentence, TranslationError> {
        self.heard.push(text.to_owned());
        Ok(Sentence {
            text: (self.answer)(text),
            ranges: ranges.iter().cloned().map(Some).collect(),
        })
    }
}

async fn translate(
    paragraph: Paragraph,
    answer: impl Fn(&str) -> String + Send,
) -> (Translated, Vec<String>) {
    translate_from("cs", paragraph, answer).await
}

pub async fn translate_from(
    language: &str,
    paragraph: Paragraph,
    answer: impl Fn(&str) -> String + Send,
) -> (Translated, Vec<String>) {
    let mut engine = Fake {
        answer,
        heard: Vec::new(),
    };
    let pair = LanguagePair::new(language, "ru");
    let translated = translate_paragraph(&mut engine, &pair, 0, &paragraph).await;
    (translated.expect("a translation"), engine.heard)
}

pub fn words(text: &str) -> Paragraph {
    Paragraph {
        text: text.to_owned(),
        links: Vec::new(),
    }
}

#[tokio::test]
async fn what_must_not_change_is_never_shown_to_the_engine() {
    let kept = [
        "19-2000145399/0800",
        "CZ65 0800 0000 1920 0014 5399",
        "https://portal.example.com/faktura?id=77&k=a.b",
        "podpora@firma.example.com",
        "firma.example.org/platba",
        "ID7301",
        "FA-2027-0114",
        "+420 601 234 567",
        // A Cyrillic letter in a Latin name, and a sign that nobody sees.
        "P\u{0430}yPal",
        "Seznam\u{200b}Pay",
    ];
    for word in kept {
        let text = format!("Posíláme vám {word} jako obvykle.");
        let (translated, heard) = translate(words(&text), |text| {
            text.replace("Posíláme vám", "Мы шлём вам")
                .replace("jako obvykle", "как обычно")
        })
        .await;
        assert_eq!(heard, ["Posíláme vám X1 jako obvykle."], "{word}");
        assert_eq!(translated.text, format!("Мы шлём вам {word} как обычно."));
        assert_eq!(translated.kept, 0);
    }
}

#[tokio::test]
async fn a_sentence_that_lost_a_mark_or_a_figure_stays_as_it_was() {
    let text = "Číslo účtu je 19-2000145399/0800. Zaplaťte 1 249,50 Kč. Děkujeme.";
    let (translated, _) = translate(words(text), |text| match text {
        "Číslo účtu je X1." => "Номер счёта.".to_owned(),
        "Zaplaťte X2." => "Заплатите X2 X2.".to_owned(),
        _ => "Спасибо.".to_owned(),
    })
    .await;
    assert_eq!(
        translated.text,
        "Číslo účtu je 19-2000145399/0800. Zaplaťte 1 249,50 Kč. Спасибо."
    );
    assert_eq!(translated.kept, 2);
}

#[tokio::test]
async fn a_date_and_a_title_do_not_end_a_sentence() {
    let text = "Die Frist endet am 15. Januar 2027. Bitte schreiben Sie Mrs. Schneider. Danke.";
    let (_, heard) = translate(words(text), str::to_owned).await;
    assert_eq!(
        heard,
        [
            "Die Frist endet am 15. Januar 2027.",
            "Bitte schreiben Sie Mrs. Schneider.",
            "Danke."
        ]
    );
}

#[tokio::test]
async fn a_link_keeps_its_words_through_marks() {
    let text = "Účet 19-2000145399/0800 najdete na www.example.com nebo zde.";
    let link = |words: &str| {
        let start = text.find(words).expect("the words");
        start..start + words.len()
    };
    let paragraph = Paragraph {
        text: text.to_owned(),
        links: vec![link("www.example.com"), link("zde")],
    };
    let (translated, _) = translate(paragraph, str::to_owned).await;
    let shown: Vec<_> = translated
        .links
        .iter()
        .map(|link| &translated.text[link.clone().expect("a place")])
        .collect();
    assert_eq!(shown, ["www.example.com", "zde"]);
}

/// Some programs send "?" for each letter that their alphabet lacks.
#[tokio::test]
async fn a_question_mark_inside_a_word_does_not_end_a_sentence() {
    for (text, count) in [
        ("Oprava za?ne v ?ervnu a skon?í v ?ervenci.", 1),
        ("P?ÍLE?ITOST pro vás. Dorazí?te?", 2),
        ("Kdy p?ijde? Zítra.", 2),
        ("Really?Certainly. Good.", 3),
    ] {
        let (_, heard) = translate(words(text), str::to_owned).await;
        assert_eq!(heard.len(), count, "{heard:?}");
    }
}
