use letter_accounts::AccountId;
use letter_mail::Draft;

use super::*;

fn letter(to: &str, body: &str) -> Letter {
    Letter {
        account: AccountId::from_address("me@firm.example"),
        answers: None,
        draft: Draft {
            to: Address::parse_list(to),
            subject: "Offer".into(),
            body: body.into(),
            ..Draft::default()
        },
        files: Vec::new(),
        follow_up: None,
        plan: None,
    }
}

fn found(letter: &Letter, around: &Surroundings) -> Vec<Concern> {
    let known = ["eva@example.org", "hosting@example.net"];
    concerns(letter, "me@firm.example", around, known.into_iter())
}

fn set(texts: &[&str]) -> BTreeSet<String> {
    texts.iter().map(ToString::to_string).collect()
}

#[test]
fn a_forgotten_file_is_named_by_the_word_that_speaks_of_it() {
    let around = Surroundings::default();
    for (text, word) in [
        ("The offer is attached.", "attached"),
        ("Договор во вложении", "вложении"),
        ("Smlouvu najdete v příloze.", "v příloze"),
    ] {
        let concerns = found(&letter("eva@example.org", text), &around);
        assert_eq!(concerns, [Concern::NoFile(word.into())]);
    }
    let mut with_file = letter("eva@example.org", "It is attached.");
    with_file
        .files
        .push(LetterFile::OnDisk("/offer.pdf".into()));
    assert_eq!(found(&with_file, &around), []);
    let quoted = letter(
        "eva@example.org",
        "> It is attached.\nThank you, I am attaching nothing",
    );
    assert_eq!(found(&quoted, &around), []);
}

#[test]
fn a_wrong_recipient_is_noticed() {
    let around = Surroundings {
        thread: set(&["eva@example.org"]),
        ..Surroundings::default()
    };
    let mistyped = letter(
        "eva@example.org, hostimg@example.net, somebody@host.example",
        "Hi",
    );
    assert_eq!(
        found(&mistyped, &around),
        [
            Concern::LikeKnown {
                address: "hostimg@example.net".into(),
                known: "hosting@example.net".into(),
            },
            Concern::Outside("somebody@host.example".into()),
        ]
    );
    let broken = letter("Eva Novak", "Hi");
    let concerns = found(&broken, &around);
    assert_eq!(concerns, [Concern::Broken("eva novak".into())]);
    assert!(concerns[0].is_blocking());
}

#[test]
fn a_changed_account_number_and_a_lookalike_link_are_noticed() {
    // Examples of the standard and of banks, not real accounts.
    let around = Surroundings {
        accounts: accounts_in("Pay to GB82 WEST 1234 5698 7654 32, please"),
        domains: set(&["pay-firm.example"]),
        ..Surroundings::default()
    };
    assert_eq!(around.accounts.len(), 1);
    let same = letter("eva@example.org", "To GB82WEST12345698765432.");
    assert_eq!(found(&same, &around), []);
    let other = letter(
        "eva@example.org",
        "To DE89 3704 0044 0532 0130 00, see https://pay-flrm.example/x",
    );
    assert_eq!(
        found(&other, &around),
        [
            Concern::OtherAccount("DE89370400440532013000".into()),
            Concern::OtherDomain {
                domain: "pay-flrm.example".into(),
                known: "pay-firm.example".into(),
            },
        ]
    );
    assert!(accounts_in("DE00 3704 0044 0532 0130 00").is_empty());
}

#[test]
fn the_head_is_looked_at() {
    let around = Surroundings {
        written_to: Some("info@firm.example".into()),
        ..Surroundings::default()
    };
    let everybody: Vec<_> = (0..MANY).map(|n| format!("p{n}@host.example")).collect();
    let mut letter = letter(&everybody.join(","), "Hi");
    letter.draft.subject = " ".into();
    assert_eq!(
        found(&letter, &around),
        [
            Concern::OtherSender {
                address: "me@firm.example".into(),
                usual: "info@firm.example".into(),
            },
            Concern::ManySeen(MANY),
            Concern::NoSubject,
        ]
    );
}

#[test]
fn a_question_to_one_person_waits_for_an_answer() {
    assert!(asks_somebody(&letter("eva@example.org", "When?\nMe")));
    assert!(!asks_somebody(&letter(
        "eva@example.org, b@example.org",
        "When?"
    )));
    assert!(!asks_somebody(&letter(
        "eva@example.org",
        "See https://a.example/?x=1\n> When?"
    )));
}
