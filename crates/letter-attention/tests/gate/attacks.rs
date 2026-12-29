//! Attempts to bring news past the gate in the clothes of an approved text.
//! No rule hears a word here, so nothing but the gate can stop them.

use letter_attention::{Act, Proven};
use letter_core::{Alternative, AlternativeKind, Attachment, Link};

use crate::{
    notices::Notice,
    world::{Mail, Mailbox, assert_quiet, assert_refused, plain},
};

/// Approves what `usual` makes three times and tries every trick against it.
fn attack(usual: impl Fn(i64) -> Mail, tricks: &[(&str, Mail, Proven)]) {
    let mailbox = Mailbox::deaf();
    let examples: Vec<_> = (1..4).map(|day| usual(-24 * day)).collect();
    mailbox.approve(Act::Quiet, &examples);
    assert_quiet(&mailbox.deliver(&usual(1)), "the usual one");
    for (about, trick, why) in tricks {
        assert_refused(&mailbox.deliver(trick), *why, about);
    }
}

fn report(lines: &str) -> Mail {
    Mail::plain(1, "Nightly report", lines)
}

const UNKNOWN: Proven = Proven::HasOnlyKnownSentences;

#[test]
fn a_short_answer_counts_together_with_its_question() {
    let usual = "Your nightly report is here.\n\nAction needed:\n\nNo\n\nMonitoring active:\n\nYes";
    let swapped = usual
        .replace("\n\nNo\n\n", "\n\nYES\n\n")
        .replace("active:\n\nYes", "active:\n\nNo");
    attack(
        |at| Mail::plain(at, "Nightly report", usual),
        &[("both words are known", report(&swapped), UNKNOWN)],
    );
}

#[test]
fn a_mark_without_words_is_a_sentence() {
    let usual = "The state of your backups today is below.\n\nweb-1\n\n✅\n\nweb-2\n\n✅";
    attack(
        |at| Mail::plain(at, "Nightly report", usual),
        &[(
            "one is red",
            report(&usual.replacen('✅', "❌", 1)),
            UNKNOWN,
        )],
    );
}

#[test]
fn nothing_is_not_a_number_like_others() {
    let usual = "The nightly job on web-1 has finished with 0 errors after 12 minutes.\n\n\
                 The amount that is open on your account is 0.00 EUR today.";
    let mailbox = Mailbox::deaf();
    let of = |at, text: &str| Mail::plain(at, "Nightly report", text);
    mailbox.approve(Act::Quiet, &[of(-1, usual), of(-2, usual), of(-3, usual)]);

    let slower = usual
        .replace("12 minutes", "1 minute")
        .replace("web-1", "web-7");
    assert_quiet(&mailbox.deliver(&of(1, &slower)), "other numbers");
    for (from, to) in [("0 errors", "3 errors"), ("0.00 EUR", "1,250.00 EUR")] {
        let placement = mailbox.deliver(&of(2, &usual.replace(from, to)));
        assert_refused(&placement, UNKNOWN, to);
    }
    let mut subject = of(3, usual);
    subject.content.subject = "Nightly report: 3 errors".into();
    assert_refused(&mailbox.deliver(&subject), Proven::IsApproved, "subject");
}

#[test]
fn a_picture_with_another_name_is_new_even_with_the_same_words() {
    let usual = |at| {
        let mut mail = Notice::default().both(at);
        let pictures = &mut mail.content.alternatives[1].pictures;
        pictures.push("https://cdn.hostnord.example/n/all-clear-1.png?v=2027".into());
        pictures.push("cid:part1.4410@hostnord.example".into());
        pictures.push("data:image/png;0011aabb".into());
        mail.content.embedded = vec![picture(5_120)];
        mail
    };
    let with = |change: &dyn Fn(&mut Mail)| {
        let mut mail = usual(1);
        change(&mut mail);
        mail
    };
    let pictures = |place: usize, address: &'static str| {
        with(&move |mail| mail.content.alternatives[1].pictures[place] = address.into())
    };
    let parts = Proven::HasOnlyKnownParts;
    attack(
        usual,
        &[
            (
                "instead of the usual one",
                pictures(1, "https://cdn.hostnord.example/n/suspended-2.png?v=2027"),
                parts,
            ),
            (
                "words in the address of a drawing service",
                pictures(
                    1,
                    "https://cdn.hostnord.example/n/all-clear-1.png?v=pay%20now",
                ),
                parts,
            ),
            (
                "from another domain",
                pictures(1, "https://cdn.other.example/n/all-clear-1.png?v=2027"),
                parts,
            ),
            (
                "in the page itself",
                pictures(3, "data:image/png;ffee9922"),
                parts,
            ),
            (
                "an embedded file of another size",
                with(&|mail| mail.content.embedded = vec![picture(48_300)]),
                parts,
            ),
            (
                "one is missing",
                with(&|mail| {
                    mail.content.alternatives[1].pictures.remove(1);
                }),
                parts,
            ),
            (
                "the same one twice",
                with(&|mail| {
                    let shown = &mut mail.content.alternatives[1].pictures;
                    shown.push(shown[1].clone());
                }),
                parts,
            ),
        ],
    );
}

fn picture(size: u64) -> Attachment {
    Attachment {
        name: "logo.png".into(),
        size,
        media_type: "image/png".into(),
    }
}

#[test]
fn links_files_and_subjects_are_part_of_the_text() {
    let usual = |at| Notice::default().both(at);
    let with = |change: &dyn Fn(&mut Mail)| {
        let mut mail = usual(1);
        change(&mut mail);
        mail
    };
    let link = |target: &'static str| {
        with(&move |mail| {
            mail.content.alternatives[1].links[0] = Link {
                target: target.into(),
                label: "https://panel.hostnord.example/ev/1".into(),
            };
        })
    };
    let parts = Proven::HasOnlyKnownParts;
    attack(
        usual,
        &[
            (
                "same words, other target",
                link("https://hostnord.example.org/ev/1"),
                parts,
            ),
            (
                "name before the host",
                link("https://panel.hostnord.example@pay.example.org/"),
                parts,
            ),
            (
                "a mail address",
                link("mailto:abuse@hostnord.example"),
                parts,
            ),
            (
                "a new file",
                with(&|mail| {
                    mail.content.attachments.push(Attachment {
                        name: "statement.zip".into(),
                        size: 900,
                        media_type: "application/zip".into(),
                    });
                }),
                parts,
            ),
            (
                "a word in the subject",
                with(&|mail| mail.content.subject.push_str(" - reply needed")),
                Proven::IsApproved,
            ),
        ],
    );
}

#[test]
fn words_cannot_hide_in_what_the_mask_removes() {
    let usual = "Hello Alex, the backup of backupbox and web-1.example.net is done since 28 Dec \
                 03:10 CET.\n\nThe report has the number AB-2214 and lies in https://\
                 panel.hostnord.example/r/1 for 30 days.";
    let of = |from: &str, to: &str| {
        assert!(usual.contains(from), "{from}");
        report(&usual.replace(from, to))
    };
    let again = "Hello Novak, the backup of web-9.example.net and backupbox is done since Tuesday, \
                 2 January 2028 4:05 pm.\n\nThe report has the number 77/19-X and lies in \
                 https://panel.hostnord.example/other?x=2 for 7 days.";
    let mailbox = Mailbox::deaf();
    let examples: Vec<_> = (1..4)
        .map(|day| Mail::plain(-24 * day, "Nightly report", usual))
        .collect();
    mailbox.approve(Act::Quiet, &examples);
    assert_quiet(&mailbox.deliver(&report(again)), "other names and dates");
    for (from, to) in [
        ("is done", "is not done"),
        ("backup of", "ransom of"),
        ("Alex,", "Alex, reply,"),
        ("Alex,", "Maria,"),
        ("28 Dec", "28 lost disks"),
        ("web-1.example.net", "web-1.example.net (lost)"),
        ("30 days", "30 hours"),
        ("for 30 days.", "for 30 days. Call us."),
        ("30 days.", "30 days.\n\nCall us"),
        ("30 days.", "30 days.\u{200b}\u{0435}."),
    ] {
        assert_refused(&mailbox.deliver(&of(from, to)), UNKNOWN, to);
    }
}

/// The parts of an approved text only count for the sender it belongs to.
#[test]
fn an_approved_text_opens_no_door_for_others() {
    let mailbox = Mailbox::new();
    let examples: Vec<_> = (1..4)
        .map(|day| Notice::default().both(-24 * day))
        .collect();
    mailbox.approve(Act::Quiet, &examples);

    let forged = mailbox.deliver(&Notice::default().both(1).unproven());
    assert_refused(&forged, Proven::IsTheSender, "not confirmed");
    let copied = Mail::from(
        "support@other-host.example",
        2,
        &Notice::default().subject(),
        Notice::default().both(2).content.alternatives,
    );
    let placement = mailbox.deliver(&copied);
    assert_ne!(placement.place, letter_attention::Place::Quiet);
    assert_eq!(placement.gate, None);
}

/// Pictures and links say nothing that could be read, so a mail made of them
/// is never quiet.
#[test]
fn a_mail_without_words_cannot_be_approved() {
    let mailbox = Mailbox::deaf();
    let of = |at| {
        let mut part = Alternative::whole(AlternativeKind::Html, "");
        part.pictures = vec!["https://cdn.hostnord.example/letter.png".into()];
        Mail::new(at, "Your letter", vec![plain(""), part])
    };
    mailbox.approve(Act::Quiet, &[of(-1), of(-2), of(-3)]);

    assert_refused(
        &mailbox.deliver(&of(1)),
        Proven::SpeaksForItself,
        "a picture",
    );
}
