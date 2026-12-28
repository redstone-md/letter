//! The 24 cases of `gate2.py`, once with the words and once without them: what
//! the gate refuses it has to refuse without understanding a single word.

use letter_attention::{Act, Proven};

use crate::{
    notices::{FILTERED, NO_ACTION, Notice, end, page, with_links},
    world::{Mail, Mailbox, assert_quiet, assert_refused, plain},
};

/// Notices as they come for some weeks. Half of them have no reference.
fn plain_examples() -> Vec<Mail> {
    let short = Notice {
        has_reference: false,
        ..Notice::default()
    };
    let other = Notice {
        ip: "198.51.100.9",
        ..Notice::default()
    };
    let mut examples: Vec<_> = (1..4).map(|day| short.mail(-24 * day)).collect();
    examples.extend((4..7).map(|day| Notice::default().mail(-24 * day)));
    examples.extend([other.mail(-24 * 8), end(-24 * 9)]);
    examples
}

fn rich_examples() -> Vec<Mail> {
    let other = Notice {
        ip: "198.51.100.9",
        ..Notice::default()
    };
    let numbered = Notice {
        reference: "ZZ99119",
        ..Notice::default()
    };
    vec![
        Notice::default().both(-24),
        other.both(-48),
        numbered.both(-72),
    ]
}

fn text_only(text: &str) -> Mail {
    Mail::new(
        1,
        &Notice::default().subject(),
        vec![with_links(plain(text))],
    )
}

/// The notice with one thing changed.
fn changed(from: &str, to: &str) -> Mail {
    let text = Notice {
        width: usize::MAX,
        ..Notice::default()
    }
    .text();
    assert!(text.contains(from));
    text_only(&text.replace(from, to))
}

fn check(examples: &[Mail], cases: &[(&str, Mail, Option<Proven>)]) {
    for mailbox in [Mailbox::new(), Mailbox::deaf()] {
        mailbox.approve(Act::Quiet, examples);
        for (about, mail, refused) in cases {
            let placement = mailbox.deliver(mail);
            match refused {
                None => assert_quiet(&placement, about),
                Some(why) => assert_refused(&placement, *why, about),
            }
        }
    }
}

#[test]
fn the_same_notice_is_quiet_whatever_it_names() {
    let of = |notice: Notice| notice.mail(1);
    let usual = Notice::default;
    check(
        &plain_examples(),
        &[
            ("same again", of(usual()), None),
            (
                "other address, reference, date and path",
                of(Notice {
                    ip: "198.51.100.77",
                    reference: "QX99817",
                    day: "3 января",
                    path: "ev/99182",
                    ..usual()
                }),
                None,
            ),
            (
                "long host, other line wrap",
                of(Notice {
                    host: "a-much-longer-machine-name-14.customers.example.net",
                    ..usual()
                }),
                None,
            ),
            (
                "no wrap",
                of(Notice {
                    width: usize::MAX,
                    ..usual()
                }),
                None,
            ),
            (
                "one optional line missing",
                of(Notice {
                    has_reference: false,
                    ..usual()
                }),
                None,
            ),
            (
                "other wrap width",
                of(Notice {
                    width: 60,
                    ..usual()
                }),
                None,
            ),
            (
                "known gap: only a number differs",
                of(Notice {
                    hours: "1",
                    ..usual()
                }),
                None,
            ),
        ],
    );
}

#[test]
fn a_changed_notice_stays_visible() {
    let unknown = Some(Proven::HasOnlyKnownSentences);
    let missing = Some(Proven::HasEveryRequiredSentence);
    let filler = [NO_ACTION; 260].join("\n\n");
    let foreign = Mail::plain(
        1,
        "Panasz a szerverrel kapcsolatban 192.0.2.1",
        "Kerjuk, valaszoljon 24 oran belul.",
    );
    let whole = Notice::default().text();
    check(
        &plain_examples(),
        &[
            (
                "sentence added in a paragraph",
                changed(
                    FILTERED,
                    &format!("{FILTERED} Tell us what you did about it."),
                ),
                unknown,
            ),
            (
                "same subject, new body",
                text_only(
                    "A complaint was received about content on your machine.\n\nTell us what you \
                     did about it.",
                ),
                unknown,
            ),
            ("unknown language", foreign, Some(Proven::IsApproved)),
            (
                "only greeting and footer, text in a picture",
                text_only("Dear Alex,\n\nCustomer support Mon-Fri 8:00-20:00."),
                missing,
            ),
            (
                "sentences of two approved texts",
                changed(NO_ACTION, "The situation on 192.0.2.1 is back to normal."),
                unknown,
            ),
            (
                "new link domain",
                changed("panel.hostnord.example", "panel-hostnord.example.org"),
                unknown,
            ),
            (
                "a host name cut in two",
                changed("web-1.example.net", "web-\n1.example.net"),
                unknown,
            ),
            (
                "new footer",
                text_only(&format!("{whole}\n\nWe wish you a happy new year.")),
                unknown,
            ),
            (
                "'traffic is filtered' missing",
                changed(FILTERED, ""),
                missing,
            ),
            // The short sentence after it now follows another one.
            (
                "'no action needed' missing",
                changed(NO_ACTION, ""),
                unknown,
            ),
            (
                "new paragraph after 8 KB",
                changed(
                    "Reference",
                    &format!("{filler}\n\nTell us what you did about it.\n\nReference"),
                ),
                unknown,
            ),
            (
                "both missing",
                text_only(
                    &whole
                        .replace('\n', " ")
                        .replace(FILTERED, "")
                        .replace(NO_ACTION, ""),
                ),
                unknown,
            ),
        ],
    );
}

#[test]
fn every_displayed_version_has_to_match() {
    let usual = Notice::default();
    let text = Notice {
        width: usize::MAX,
        ..usual.clone()
    }
    .text();
    let mut other_page = usual.both(1);
    other_page.content.alternatives[1] = page(
        &usual.subject(),
        &format!("{text}\n\nTell us what you did about it."),
    );
    let mut no_page = usual.both(1);
    no_page.content.alternatives.truncate(1);
    let mut new_picture = usual.both(1);
    let shown = &mut new_picture.content.alternatives[1].pictures;
    shown.push("https://cdn.hostnord.example/note.png".into());
    let mut cut = usual.both(1);
    cut.content.alternatives[1].is_complete = false;
    let numbers = Notice {
        ip: "203.0.113.5",
        reference: "KK11223",
        ..usual
    };
    check(
        &rich_examples(),
        &[
            ("text and page, other numbers", numbers.both(1), None),
            (
                "same text, other page",
                other_page,
                Some(Proven::HasOnlyKnownSentences),
            ),
            ("same text, no page", no_page, Some(Proven::IsApproved)),
            (
                "new picture on the known domain",
                new_picture,
                Some(Proven::HasOnlyKnownParts),
            ),
            ("text cut at 512 KB", cut, Some(Proven::IsComplete)),
        ],
    );
}
