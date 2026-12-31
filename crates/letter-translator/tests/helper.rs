//! The helper with the side that starts it.

use std::{fs, path::PathBuf, sync::Arc};

use letter_translate::{
    Catalogue, LanguagePair, LocalTranslator, ModelStore, Models, Order, Paragraph, Program,
    Translated, TranslationError, Translator,
};
use tokio::sync::mpsc;

/// A folder with real models, `<from>-<to>/<version>/`, for the last test.
const MODELS: &str = "LETTER_TEST_MODELS";

fn translator(catalogue: &Arc<Catalogue>, folder: PathBuf) -> (LocalTranslator, Arc<Models>) {
    let models = Arc::new(Models::new(folder, String::new()).expect("a store"));
    let program = Program {
        path: env!("CARGO_BIN_EXE_letter-translator").into(),
        arguments: Vec::new(),
    };
    let translator = LocalTranslator::new(program, catalogue.clone(), models.clone());
    (translator, models)
}

async fn translate(
    translator: &LocalTranslator,
    from: &str,
    paragraphs: Vec<Paragraph>,
) -> Result<Vec<Translated>, TranslationError> {
    let (sink, mut answers) = mpsc::unbounded_channel();
    let pair = LanguagePair::new(from, "ru");
    translator
        .translate(Order { pair, paragraphs }, sink)
        .await?;
    let mut all = Vec::new();
    while let Some(answer) = answers.recv().await {
        all.push(answer);
    }
    Ok(all)
}

#[tokio::test]
async fn a_helper_that_breaks_is_an_error_and_not_a_text() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut catalogue = Catalogue::built_in();
    for model in &mut catalogue.models {
        (model.model.size, model.vocab.size) = (4, 4);
    }
    let catalogue = Arc::new(catalogue);
    let (translator, models) = translator(&catalogue, folder.path().to_owned());
    let paragraph = || Paragraph {
        text: "Dobrý den.".to_owned(),
        links: Vec::new(),
    };
    let missing = translate(&translator, "cs", vec![paragraph()]).await;
    assert!(matches!(missing, Err(TranslationError::Missing)));

    let pair = LanguagePair::new("cs", "ru");
    for model in catalogue.route(&pair).expect("a route") {
        let path = models.path(model);
        fs::create_dir_all(&path).expect("the folder of the model");
        fs::write(path.join("model"), "junk").expect("a broken model");
        fs::write(path.join("vocab"), "junk").expect("a broken list");
        assert!(models.has(model));
    }
    let broken = translate(&translator, "cs", vec![paragraph()]).await;
    assert!(matches!(broken, Err(TranslationError::Ended)), "{broken:?}");
}

/// It needs 83 MB of models, so it does nothing without them.
#[tokio::test]
async fn czech_and_german_mail_becomes_russian() {
    let Some(folder) = std::env::var_os(MODELS) else {
        eprintln!("not tried: {MODELS} names no folder");
        return;
    };
    let catalogue = Arc::new(Catalogue::built_in());
    let (translator, _) = translator(&catalogue, folder.into());
    let text = "Server db-03 neodpovídá od 14:05. Fakturu si můžete stáhnout zde.";
    let start = text.find("stáhnout zde").expect("the link");
    let link = start..start + "stáhnout zde".len();
    let paragraph = Paragraph {
        text: text.to_owned(),
        links: vec![link],
    };
    let answers = translate(&translator, "cs", vec![paragraph])
        .await
        .expect("a translation");
    let [answer] = answers.as_slice() else {
        panic!("one paragraph gives one answer");
    };
    assert!(
        answer.text.contains("db-03 не отвечает с 14:05"),
        "{}",
        answer.text
    );
    let link = answer.links[0].clone().expect("the link");
    assert!(
        answer.text[link.clone()].contains("скачать"),
        "{}",
        &answer.text[link]
    );

    // Sentences of invoices and parcels, none of which may stay behind.
    for (from, text, figures) in [
        ("de", "Die Kaution beträgt 1.700 €.", "1\u{a0}700 €"),
        ("de", "Bitte zahlen Sie 5,00 € in bar.", "5,00 €"),
        ("de", "Sie haben 2 Tage Zeit, um zu antworten.", "2 дня"),
        ("de", "Um 19 Uhr beginnt das Treffen.", "19:00"),
        ("cs", "Máte 3 dny na vyzvednutí balíku.", "3 дня"),
        (
            "cs",
            "Zaplaťte prosím 12.450,50 Kč do 15. 1. 2027.",
            "12\u{a0}450,50 Kč",
        ),
        (
            "cs",
            "Sleva 20 % platí do 31. 12. 2026 23:59.",
            "31. 12. 2026 23:59",
        ),
    ] {
        let paragraph = Paragraph {
            text: text.to_owned(),
            links: Vec::new(),
        };
        let answers = translate(&translator, from, vec![paragraph]).await;
        let answer = &answers.expect("a translation")[0];
        assert_eq!(answer.kept, 0, "{text}");
        assert!(answer.text.contains(figures), "{}", answer.text);
    }
}
