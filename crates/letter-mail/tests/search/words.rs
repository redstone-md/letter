//! Words, their beginnings and their mistakes in four languages.

use letter_core::Address;
use letter_mail::{Correction, FolderRole, MessageState};

use crate::archive::{Archive, mail, subjects, with_file};

/// One mail for each language, with a word that its subject does not have.
fn four_languages() -> Archive {
    let archive = Archive::new();
    for (days, subject, body) in [
        (1, "Your invoice", "The maintenance begins tomorrow."),
        (2, "Договор и счёт", "Оплатите обслуживание сервера."),
        (3, "Рахунок за під'їзд", "Просимо підтвердити отримання."),
        (4, "Faktura za připojení", "Vyúčtování najdete v příloze."),
    ] {
        archive.add(&mail(subject, days, body));
    }
    archive
}

#[test]
fn words_and_their_beginnings_are_found_whatever_their_accents() {
    let archive = four_languages();
    for (typed, subject) in [
        ("invo", "Your invoice"),
        ("MAINTEN", "Your invoice"),
        ("счет", "Договор и счёт"),
        ("обслуж договор", "Договор и счёт"),
        ("підʼїзд", "Рахунок за під'їзд"),
        ("підїзд", "Рахунок за під'їзд"),
        ("підтв", "Рахунок за під'їзд"),
        ("pripojeni", "Faktura za připojení"),
        ("vyúčt", "Faktura za připojení"),
    ] {
        let results = archive.find(typed);
        assert_eq!(subjects(&results), [subject], "{typed}");
        assert_eq!(results.corrected, [], "{typed}");
    }
}

#[test]
fn typing_mistakes_are_repaired_and_named() {
    let archive = four_languages();
    for (typed, subject, meant) in [
        ("invioce", "Your invoice", "invoice"),
        ("maintenence", "Your invoice", "maintenance"),
        ("договр", "Договор и счёт", "договор"),
        ("обслужывания", "Договор и счёт", "обслуживание"),
        ("рахуонк", "Рахунок за під'їзд", "рахунок"),
        ("підвтердити", "Рахунок за під'їзд", "підтвердити"),
        ("fatkura", "Faktura za připojení", "faktura"),
        ("vyuctovni", "Faktura za připojení", "vyuctovani"),
        // Not finished, and wrong already.
        ("mianten", "Your invoice", "maintenance"),
    ] {
        let results = archive.find(typed);
        assert_eq!(subjects(&results), [subject], "{typed}");
        let correction = Correction {
            word: typed.into(),
            instead: vec![meant.into()],
            is_known: false,
        };
        assert_eq!(results.corrected, [correction], "{typed}");
    }
}

#[test]
fn a_mistake_that_others_made_too_does_not_end_the_search() {
    let archive = four_languages();
    archive.add(&mail("Private", 9, "Where is my reciept?"));
    archive.add(&mail("Shop", 8, "Your receipt for the bicycle"));

    assert_eq!(archive.subjects("reciept"), ["Private"]);
    assert_eq!(archive.subjects("reciept bicycle"), ["Shop"]);
}

#[test]
fn known_words_that_no_mail_has_together_are_not_called_unknown() {
    let archive = Archive::new();
    archive.add(&mail("Rack 12", 1, "The rack is mounted."));
    archive.add(&mail("Contract", 2, "The contract is signed."));
    archive.add(&mail("Track", 3, "A track for the contract."));

    let results = archive.find("rack contract");
    assert_eq!(results.apart, ["rack", "contract"]);
    assert!(results.corrected.iter().all(|word| word.is_known));

    // Here one of the words is nowhere.
    let results = archive.find("mounted contrakt");
    assert!(results.apart.is_empty());
    let known: Vec<_> = results.corrected.iter().map(|word| word.is_known).collect();
    assert!(known.is_empty() || known.contains(&false));
}

#[test]
fn numbers_and_quotes_are_never_repaired() {
    let archive = Archive::new();
    archive.add(&mail("Ticket 47110", 1, "Host Nord"));

    for typed in ["47111", "\"host nort\"", "nor"] {
        let results = archive.find(typed);
        assert_eq!(results.corrected, [], "{typed}");
    }
    assert!(archive.find("47111").messages.is_empty());
}

#[test]
fn another_keyboard_layout_is_offered_and_not_taken() {
    let archive = four_languages();
    archive.add(&mail("Order 2345", 9, ""));
    for (typed, meant) in [
        ("cxtn", "счет"),
        ("ljujdjh", "договор"),
        ("штмщшсу", "invoice"),
        ("hf[eyjr", "рахунок"),
        ("ěščř", "2345"),
        ("invoice vfbyntyfyct", ""),
    ] {
        let results = archive.find(typed);
        assert!(results.messages.is_empty(), "{typed}");
        let offered = results.other_layout.map(|words| words.join(" "));
        assert_eq!(offered.unwrap_or_default(), meant, "{typed}");
    }
}

#[test]
fn file_names_are_found_with_the_message_and_on_their_own() {
    let archive = Archive::new();
    let bill = with_file(
        mail("Your order", 2, "See the file"),
        "logo.png",
        "image/png",
    );
    let bill = with_file(bill, "Faktura_2025-11.pdf", "application/pdf");
    let id = archive.add(&bill);
    archive.add(&mail("Faktura", 1, "No file"));

    let results = archive.find("faktura 2025");
    assert_eq!(results.files.len(), 1);
    let file = &results.files[0];
    assert_eq!((file.message, file.index, file.size), (id, 1, 2048));
    assert_eq!(file.name, "Faktura_2025-11.pdf");
    assert_eq!(archive.subjects("faktura"), ["Faktura", "Your order"]);
    // Two files may not share the words of one search.
    assert!(archive.find("logo faktura").files.is_empty());
    let pictures = archive.find("has:picture").files;
    assert_eq!(pictures.len(), 1);
    assert_eq!(pictures[0].name, "logo.png");
}

#[test]
fn copies_of_one_message_count_once() {
    let archive = Archive::new();
    let mut ours = mail("Contract", 1, "Text");
    ours.content.from = vec![Address::new("Eva", crate::archive::OWNER)];
    let theirs = mail("Contract", 3, "Text");
    for role in [FolderRole::Trash, FolderRole::Archive, FolderRole::Inbox] {
        archive.add_to(role, &theirs, MessageState::default());
    }
    for role in [FolderRole::Sent, FolderRole::Other] {
        archive.add_to(role, &ours, MessageState::default());
    }

    let results = archive.find("contract");

    assert_eq!((results.messages.len(), results.total), (2, 2));
    let in_trash = archive.find("contract in:trash");
    assert_eq!(in_trash.total, 1);
}

#[test]
fn hostile_input_is_only_text() {
    let archive = four_languages();
    let long = "w ".repeat(5000);
    let one = "w1".repeat(50_000);
    let folders: String = (0..2000).map(|number| format!("in:n{number} ")).collect();
    for typed in [
        "\" OR *",
        "NEAR(a b)",
        "marks:x",
        "a1",
        "-",
        "{subject}",
        &long,
        &one,
        &folders,
        "\0",
        "invoice\0nowhere",
        "from:a\0b",
        "case:4\0 7",
        "\u{301}",
    ] {
        let (query, _) = letter_mail::SearchQuery::parse(typed, &[]);
        assert!(archive.answer(&query).messages.is_empty(), "{typed:.20}");
    }
    assert_eq!(archive.find(&long).left_out.len(), 5000 - 24);
    assert_eq!(archive.find(&one).left_out, [one]);
}

#[test]
fn a_known_word_is_not_changed_when_a_chip_is_the_reason() {
    let archive = Archive::new();
    archive.add(&mail("Invoice", 1, "Text"));
    let more = with_file(mail("Invoices", 2, "Text"), "a.pdf", "application/pdf");
    archive.add(&more);

    let results = archive.find("invoice has:picture");

    assert_eq!((results.total, results.corrected), (0, Vec::new()));
    assert!(results.obstacle.is_some());
}
