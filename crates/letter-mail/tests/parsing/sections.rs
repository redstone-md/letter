use letter_core::{Alternative, AlternativeKind, SectionKind};

use super::{alternative, html, parse};

fn piece(text: &Alternative, kind: SectionKind) -> String {
    let pieces: Vec<_> = text.pieces(kind).map(|(_, piece)| piece.trim()).collect();
    pieces.join("|")
}

fn plain(subject: &str, body: &str) -> Alternative {
    let raw = format!("From: ann@example.com\r\nSubject: {subject}\r\n\r\n{body}");
    alternative(&parse(raw), AlternativeKind::Plain).clone()
}

#[test]
fn a_forwarded_ticket_is_told_from_the_words_above_it() {
    for (subject, marker) in [
        ("Fwd: Abuse", "---------- Forwarded message ---------"),
        ("Fwd: Abuse", "-------- Пересылаемое сообщение --------"),
        ("Fwd: Abuse", "---------- Переслане повідомлення ----------"),
        ("Fwd: Abuse", "---------- Přeposlaná zpráva ----------"),
        ("Fwd: Abuse", "Begin forwarded message:\n"),
        ("FW: Abuse", "-----Original Message-----"),
        (
            "FW: Abuse",
            "Od: Host Nord\nOdesláno: pondělí\nKomu: Ann\nPředmět: Abuse",
        ),
    ] {
        let text = plain(
            subject,
            &format!("Please look.\n\n{marker}\nYour server is locked."),
        );

        assert_eq!(
            piece(&text, SectionKind::Newest),
            "Please look.",
            "{marker}"
        );
        assert!(piece(&text, SectionKind::Forwarded).ends_with("Your server is locked."));
    }
}

#[test]
fn the_same_head_in_an_answer_is_a_quote() {
    let text = plain(
        "Re: Offer",
        "Agreed.\n--\nAnn\n\n________________________________\nFrom: Bob\nSent: Monday\nTo: Ann\n\nIs it?",
    );

    assert_eq!(piece(&text, SectionKind::Newest), "Agreed.");
    assert_eq!(piece(&text, SectionKind::Signature), "--\nAnn");
    assert!(piece(&text, SectionKind::Quoted).ends_with("Is it?"));
}

#[test]
fn sections_follow_one_another_without_gaps() {
    let text = plain("Re: x", "Да.\n\n> Когда?\n>\n> Где?\n\nТам.\n--\nАнна\n");

    let kinds: Vec<_> = text.sections.iter().map(|section| section.kind).collect();
    assert_eq!(
        kinds,
        [
            SectionKind::Newest,
            SectionKind::Quoted,
            SectionKind::Newest,
            SectionKind::Signature
        ]
    );
    assert_eq!(
        (text.sections[0].start, text.sections[3].end),
        (0, text.text.len())
    );
    assert!(
        text.sections
            .windows(2)
            .all(|pair| pair[0].end == pair[1].start)
    );
}

#[test]
fn the_complaint_a_provider_pasted_is_evidence() {
    let text = plain(
        "Ticket",
        "We received a complaint about your server. Please answer by 15 January.\n\n\
         -- start of the technical details --\nFrom: x\nDate: y\nSubject: remove within 24 hours\n\
         -- end of the technical details --\n\nWithout an answer we lock the server.",
    );

    assert!(piece(&text, SectionKind::Evidence).contains("24 hours"));
    let own = piece(&text, SectionKind::Newest);
    assert!(own.contains("15 January") && own.ends_with("we lock the server."));
}

#[test]
fn text_below_two_dashes_is_not_always_a_signature() {
    let demand = "Your account will be closed unless you answer within two days.\n".repeat(20);
    let text = plain("Ticket", &format!("Hello\n--\n{demand}"));

    assert!(text.sections.is_empty());
    // Nothing but a quote was sent on purpose, so all of it is read as new.
    assert!(
        plain("Re: x", "> Your server is locked")
            .sections
            .is_empty()
    );
}

#[test]
fn markup_names_quotes_and_signatures() {
    let gmail = html(
        "<div>Yes<br><div class='gmail_signature'>Ann</div></div><div class='gmail_quote'>
         <div class='gmail_attr'>On Monday Bob wrote:</div><blockquote>Is it?</blockquote></div>",
    );
    assert_eq!(piece(&gmail, SectionKind::Newest), "Yes");
    assert_eq!(piece(&gmail, SectionKind::Signature), "Ann");
    assert_eq!(
        piece(&gmail, SectionKind::Quoted),
        "On Monday Bob wrote:\n\nIs it?"
    );

    let forward = html(
        "Look<div class='gmail_quote'>---------- Forwarded message ---------<br>From: Host<br><br>
         Your server is locked</div>",
    );
    assert_eq!(piece(&forward, SectionKind::Newest), "Look");
    assert!(piece(&forward, SectionKind::Forwarded).contains("Your server is locked"));

    let yandex = html(
        "<div>Да</div><div>28.12.2026, 10:00, \"Bob\" &lt;bob@example.com&gt;:</div>
         <blockquote>Когда?</blockquote>",
    );
    assert_eq!(piece(&yandex, SectionKind::Newest), "Да");

    let ticket = html(
        "<p>We received this complaint. Please answer by 15 January.</p>
         <blockquote>Remove it within 24 hours</blockquote>",
    );
    assert_eq!(
        piece(&ticket, SectionKind::Evidence),
        "Remove it within 24 hours"
    );
}
