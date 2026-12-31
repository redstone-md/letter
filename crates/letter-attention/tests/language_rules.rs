//! What the word rules make of the parts, headers and limits of a mail.

mod language_support;

use language_support::{RULES, corpus::labels, deadlines, evidence, plain, read, sections};
use letter_attention::{
    AutomaticAnswer, Finding, Language, LanguageRules, Loss, ObjectKind, OwnObject, TextFacts, What,
};
use letter_core::{Alternative, AlternativeKind, Attachment, SectionKind, SourceRange};

fn has(facts: &TextFacts, what: &What) -> bool {
    facts
        .findings
        .iter()
        .any(|found| found.counts && found.what == *what)
}

fn losses(facts: &TextFacts) -> Vec<&Finding> {
    let found = facts.findings.iter();
    found
        .filter(|found| matches!(found.what, What::Loss(_)))
        .collect()
}

/// The ten sentences of the closing rule in specification 5.4.
#[test]
fn only_a_closing_that_happened_is_a_fact() {
    let fact = What::Ended { is_fact: true };
    for text in [
        "Ticket #417 has been closed. Thank you.",
        "Ваше обращение закрыто. Спасибо.",
        "Звернення закрито.",
        "Váš tiket byl uzavřen.",
    ] {
        let facts = read(plain("Ticket", text));
        assert!(
            has(&facts, &fact) && losses(&facts).is_empty(),
            "{text}: {facts:?}"
        );
    }
    for text in [
        "If we do not hear from you, this ticket will be closed and the server locked in 24 hours.",
        "Your ticket will be closed on Friday.",
        "The ticket was not closed.",
        "Если вы не ответите, обращение будет закрыто.",
        "Якщо ви не відповісте, звернення буде закрито.",
        "Pokud neodpovíte, tiket bude uzavřen.",
    ] {
        let facts = read(plain("Ticket", text));
        assert!(!has(&facts, &fact), "{text}: {facts:?}");
    }
    let locked = read(plain(
        "",
        "Ticket #417 closed: no answer received, the IP has been locked.",
    ));
    assert!(has(&locked, &What::Loss(Loss::Suspended)), "{locked:?}");
}

#[test]
fn a_denied_loss_is_none() {
    for text in [
        "Your account will not be suspended. Your server is no longer blocked.",
        "Ваш аккаунт не заблокирован, услуги не будут отключены.",
        "Ваш акаунт не заблоковано, послуги не буде відключено.",
        "Váš účet nebyl zablokován a služby nebudou odpojeny.",
    ] {
        let facts = read(plain("Notice", text));
        assert!(losses(&facts).is_empty(), "{text}: {facts:?}");
    }
}

#[test]
fn headers_tell_a_machine_from_an_answer() {
    let answer = "Hello, we have checked it: the disk was replaced and your server runs again.";
    let automatic = |submitted: Option<&str>, subject: &str, text: &str| {
        let mut content = plain(subject, text);
        content.auto_submitted = submitted.map(str::to_owned);
        read(content).automatic
    };
    let away = "I am out of the office until 5 January.";
    let received = "Thank you, we have received your request.";
    assert_eq!(automatic(None, "Re: Broken disk", answer), None);
    assert_eq!(automatic(Some("no"), "Re: Broken disk", answer), None);
    let replied = Some("auto-replied");
    assert_eq!(
        automatic(replied, "Re: Disk", received),
        Some(AutomaticAnswer::Receipt)
    );
    assert_eq!(
        automatic(replied, "Re: Disk", away),
        Some(AutomaticAnswer::Absence)
    );
    assert_eq!(
        automatic(replied, "Re: Disk", "Beep."),
        Some(AutomaticAnswer::Other)
    );
    // A person who mentions a received parcel, and a receipt with a threat.
    assert_eq!(
        automatic(None, "Re: Parcel", "Your parcel has been received, thanks!"),
        None
    );
    let threat = "We have received your request and will get back to you. Your server is locked.";
    assert_eq!(automatic(None, "Request", threat), None);
}

#[test]
fn quotes_and_logs_are_found_but_do_not_count() {
    let demand = "Please answer within 24 hours or your server will be suspended.\n";
    let long = "I had a look at the machine today and everything seems to be fine. ".repeat(4);
    for kind in [
        SectionKind::Quoted,
        SectionKind::Evidence,
        SectionKind::Signature,
        SectionKind::Forwarded,
    ] {
        let facts = read(sections(
            "Server",
            &[(SectionKind::Newest, &long), (kind, demand)],
        ));
        assert!(
            !losses(&facts).is_empty() && !deadlines(&facts).is_empty(),
            "{kind:?}"
        );
        let old: Vec<_> = facts
            .findings
            .iter()
            .filter(|found| found.section == kind)
            .collect();
        assert!(old.iter().all(|found| !found.counts), "{kind:?}: {old:?}");
    }
    // With little text of its own the forwarded mail is the message.
    let parts = [
        (SectionKind::Newest, "FYI\n"),
        (SectionKind::Forwarded, demand),
    ];
    assert!(has(
        &read(sections("Fwd: Server", &parts)),
        &What::Loss(Loss::Suspended)
    ));
}

#[test]
fn every_finding_points_at_its_words() {
    let text = "Добрый день!\n\nВаш сервер будет заблокирован через 24 часа.";
    let facts = read(plain("Уведомление", text));
    let words = |source: &SourceRange| text.get(source.start..source.end);
    assert_eq!(
        words(&losses(&facts)[0].source),
        Some("сервер будет заблокирован")
    );
    let sentence = Some("Ваш сервер будет заблокирован через 24 часа.");
    assert_eq!(words(&deadlines(&facts)[0].quote.source), sentence);
}

#[test]
fn own_servers_are_recognised_as_they_are_written() {
    let object = |kind, value: &str| OwnObject {
        kind,
        value: value.into(),
    };
    let objects = [
        object(ObjectKind::Host, "web-1"),
        object(ObjectKind::Address, "192.0.2.14"),
        object(ObjectKind::Domain, "example.org"),
    ];
    let names = |text: &str| -> Vec<String> {
        let facts = RULES.read(&evidence(plain("Notice", text)), &objects);
        let names = facts
            .findings
            .into_iter()
            .filter_map(|found| match found.what {
                What::Names(object) => Some(object.value),
                _ => None,
            });
        names.collect()
    };
    for (text, expected) in [
        ("The server WEB-1 is down.", vec!["web-1"]),
        ("Attack on 192.0.2[.]14 from outside.", vec!["192.0.2.14"]),
        ("Port 192.0.2.14:22 is open.", vec!["192.0.2.14"]),
        (
            "See https://shop.example.org/a for details.",
            vec!["example.org"],
        ),
        ("web-12, 192.0.2.140 and notexample.org are others.", vec![]),
        ("Write to anna@example.org about it.", vec![]),
    ] {
        assert_eq!(names(text), expected, "{text}");
    }
}

#[test]
fn a_short_note_with_a_document_points_to_it() {
    let with_file = |text: &str, name: &str| {
        let mut content = plain("Hello", text);
        content.attachments = vec![Attachment {
            name: name.into(),
            size: 10,
            media_type: String::new(),
        }];
        has(&read(content), &What::SeeFile)
    };
    assert!(with_file("Best regards, Tom", "notice.pdf"));
    assert!(!with_file("Best regards, Tom", "logo.png"));
    assert!(!with_file(
        &"We met yesterday and talked about the garden. ".repeat(8),
        "notes.pdf"
    ));
}

#[test]
fn both_alternatives_are_read() {
    let mut content = plain("News", "Have a nice day.");
    let html = Alternative::whole(AlternativeKind::Html, "Your account has been suspended.");
    content.alternatives.push(html);
    assert!(has(&read(content), &What::Loss(Loss::Suspended)));
}

#[test]
fn languages_are_told_apart_and_foreign_ones_are_not_guessed() {
    for (text, expected) in [
        (
            "Your server sends unwanted mail, please have a look at it.",
            Some(Language::English),
        ),
        (
            "Ваш сервер рассылает нежелательную почту, проверьте его.",
            Some(Language::Russian),
        ),
        (
            "Ваш сервер розсилає небажану пошту, перевірте його.",
            Some(Language::Ukrainian),
        ),
        (
            "Váš server rozesílá nevyžádanou poštu, zkontrolujte ho prosím.",
            Some(Language::Czech),
        ),
        (
            "Ihr Server verschickt unerwünschte E-Mails. Bitte antworten Sie innerhalb von 24 Stunden, sonst wird er gesperrt.",
            None,
        ),
        (
            "Twój serwer wysyła niechcianą pocztę. Prosimy o odpowiedź w ciągu 24 godzin, inaczej zostanie zablokowany.",
            None,
        ),
        (
            "Az Ön szervere kéretlen leveleket küld. Kérjük, válaszoljon 24 órán belül, különben letiltjuk.",
            None,
        ),
        ("OK", Some(Language::English)),
        ("Danke, passt", None),
        ("Merci, ça marche", None),
    ] {
        assert_eq!(read(plain("", text)).language, expected, "{text}");
    }
}

#[test]
fn a_foot_with_the_owner_of_the_text_hides_no_complaint_loss_or_date() {
    let found = |text: &str| labels(&read(plain("Notice", text)));
    let foot = "Your report is ready.\n\n© 2026 Host Nord. All copyright claims reserved.";
    assert!(!found(foot).contains("abuse"), "{:?}", found(foot));
    let complaint =
        found("Copyright complaint of 28 December 2026: remove the film within 24 hours.");
    assert!(complaint.contains("abuse"), "{complaint:?}");
    assert!(complaint.contains("at=2026-12-29T10:00"), "{complaint:?}");
    for mark in [
        "© 2026 Agence Colin. Votre page viole notre droit d'auteur, retirez la photo.",
        "Hello,\n\nPhoto © 2024 Mira Holt: used on your site without permission, copyright claim.",
    ] {
        assert!(found(mark).contains("abuse"), "{mark}: {:?}", found(mark));
    }
    let closing = found("© 2026 Host Nord\nYour domain will be closed on 5 January 2027.");
    assert!(closing.contains("closed"), "{closing:?}");
    assert!(
        closing
            .iter()
            .any(|label| label.starts_with("at=2027-01-05")),
        "{closing:?}"
    );
}
