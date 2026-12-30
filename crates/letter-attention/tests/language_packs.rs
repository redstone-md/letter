//! The packs of all languages: complete, loaded when needed, and never
//! trusted with more than they know.

mod language_support;

use std::{fs, sync::Arc};

use language_support::{deadlines, evidence, local, plain, read};
use letter_attention::{
    Language, LanguageRules, Loss, Mistake, Packs, PacksError, What, WordRules,
};

fn losses(text: &str) -> Vec<Loss> {
    let facts = read(plain("Info", text));
    let found = facts.findings.iter().filter(|found| found.counts);
    found
        .filter_map(|found| match found.what {
            What::Loss(loss) => Some(loss),
            _ => None,
        })
        .collect()
}

#[test]
fn no_pack_has_a_mistake() {
    let packs = Packs::shared();
    assert_eq!(packs.heads().count(), 39);
    for (language, _) in packs.heads() {
        let mistakes = packs.mistakes(language);
        let lines: Vec<_> = mistakes.iter().map(ToString::to_string).collect();
        assert!(lines.is_empty(), "{}", lines.join("\n"));
    }
}

#[test]
fn only_complete_packs_may_call_mail_ordinary() {
    for (text, language) in [
        (
            "Hello, we have received your payment and thank you for your trust.",
            Some(Language::English),
        ),
        // Nobody asks and no list has the words, so a pack that may not judge
        // has to leave it in sight.
        (
            "Hallo Jana, bei uns tropft es seit einer Stunde durch die Küchendecke, das kommt \
             aus deiner Wohnung.",
            None,
        ),
        (
            "Guten Tag, wir haben Ihre Zahlung erhalten und danken Ihnen für das Vertrauen.",
            None,
        ),
        (
            "Bonjour, nous avons bien reçu votre paiement et nous vous remercions de votre confiance.",
            None,
        ),
        (
            "Dzień dobry, otrzymaliśmy Państwa płatność i dziękujemy za zaufanie, jakim nas Państwo darzą.",
            None,
        ),
        (
            "Kære kunde, vi har modtaget din betaling og siger mange tak for din tillid til os.",
            None,
        ),
        (
            "Hyvä asiakas, olemme vastaanottaneet maksunne ja kiitämme teitä luottamuksesta.",
            None,
        ),
    ] {
        assert_eq!(read(plain("Info", text)).language, language, "{text}");
    }
}

#[test]
fn an_english_footer_does_not_vouch_for_a_foreign_text() {
    let text = "Għażiż klijent, il-kont tiegħek jingħalaq f'Jannar jekk ma tħallasx il-fattura \
        li għadha pendenti.\n\nThis message is confidential and intended only for the addressee. \
        If you received it in error, please delete it.";
    assert_eq!(read(plain("Avviż", text)).language, None);
}

#[test]
fn a_pack_is_loaded_by_the_first_mail_that_needs_it() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/words");
    let (packs, mistakes) = Packs::from_folder(folder.as_ref());
    assert!(mistakes.is_empty(), "{mistakes:?}");
    let packs = Arc::new(packs);
    let rules = WordRules::with_packs(Arc::clone(&packs));
    let english = "Your invoice is attached. Thank you for being our customer this year.";
    rules.read(&evidence(plain("Invoice", english)), &[]);
    assert!(!packs.in_use().contains(&Language::German));
    let german = "Ihre Rechnung finden Sie im Anhang. Vielen Dank, dass Sie unser Kunde sind.";
    rules.read(&evidence(plain("Rechnung", german)), &[]);
    let used = packs.in_use();
    assert!(used.contains(&Language::German), "{used:?}");
    assert!(!used.contains(&Language::Polish), "{used:?}");
}

#[test]
fn german_is_read_however_it_is_typed() {
    for text in [
        "Ihre Rechnung vom 1. Dezember ist überfällig.",
        "Ihre Rechnung vom 1. Dezember ist ueberfaellig.",
        "Ihre Rechnung vom 1. Dezember ist uberfallig.",
        "IHRE RECHNUNG VOM 1. DEZEMBER IST ÜBERFÄLLIG.",
    ] {
        assert_eq!(losses(text), [Loss::Overdue], "{text}");
    }
}

#[test]
fn a_german_deadline_may_stand_in_the_middle_of_a_sentence() {
    let text = "Bitte senden Sie uns die Unterlagen bis 14.1. unterschrieben zurück.";
    let facts = read(plain("Vertrag", text));
    let days: Vec<_> = deadlines(&facts).iter().map(|found| found.at).collect();
    assert_eq!(days, [Some(local("2027-01-14T23:59"))]);
}

/// The way to write a pack: a file with a mistake names it, and the others
/// keep working.
#[test]
fn the_check_names_the_mistakes_of_a_pack() {
    let folder = tempfile::tempdir().expect("a folder");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/words/de");
    let target = folder.path().join("de");
    fs::create_dir(&target).expect("a folder");
    let copy = |name: &str, add: &str| {
        let text = fs::read_to_string(format!("{source}/{name}")).expect("a pack");
        fs::write(target.join(name), text + add).expect("a written file");
    };
    copy("language.toml", "");
    copy("words.toml", "\n[sets.nested]\n");
    let (packs, _) = Packs::from_folder(folder.path());
    assert!(!packs.mistakes(Language::German).is_empty());

    let words = fs::read_to_string(format!("{source}/words.toml")).expect("a pack");
    let words = words.replacen("[sets]", "[sets]\nnobody_uses_this = [\"abc\"]", 1);
    fs::write(target.join("words.toml"), words).expect("a written file");
    let (packs, _) = Packs::from_folder(folder.path());
    let mistakes = packs.mistakes(Language::German);
    assert!(
        matches!(&mistakes[..], [PacksError::Content(_, Mistake::UnusedSet(name))] if name == "nobody_uses_this"),
        "{mistakes:?}"
    );
}
