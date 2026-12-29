//! What designed mail changes in every copy: the addresses of pictures that
//! count readers, names in the middle of a sentence, numbers.

use letter_attention::{Act, GateAnswer, Place, Proven};

use crate::{
    notices::Notice,
    world::{Mail, Mailbox, assert_quiet, assert_refused},
};

fn with_picture(at: i64, address: &str) -> Mail {
    let mut mail = Notice::default().both(at);
    mail.content.alternatives[1].pictures.push(address.into());
    mail
}

/// Each line is one service: how it writes the address in four mails.
#[test]
fn a_counting_picture_does_not_make_a_new_text() {
    let services = [
        [
            "https://t.hostnord.example/o/3f9a1c77e2b04d5c.gif",
            "https://t.hostnord.example/o/QxZkPfaBcDeRtYuIoP.gif",
            "https://t.hostnord.example/o/550e8400-e29b-41d4-a716-446655440000.gif",
            "https://t.hostnord.example/o/1b2c3d4e5f607182.gif",
        ],
        [
            "https://t.hostnord.example/open?u=550e8400-e29b-41d4-a716-446655440000&m=771",
            "https://t.hostnord.example/open?u=6ba7b810-9dad-11d1-80b4-00c04fd430c8&m=8",
            "https://t.hostnord.example/open?u=abcdefab-cafe-4bed-8dad-0123456789ab&m=12099",
            "https://t.hostnord.example/open?u=12345678-1234-4abc-9def-aaaabbbbcccc&m=1",
        ],
        [
            "https://p1.hostnord.example/wf/open?upn=u001.QxZkPfaBcDeRtYuIoP-2BsW-2FqL3d-3D",
            "https://p2.hostnord.example/wf/open?upn=u001.aGVsbG8gd29ybGQtMTIz",
            "https://p9.hostnord.example/wf/open?upn=u001.Zm9vYmFyQmF6-2FQuux-2B-3D-3D",
            "https://p2.hostnord.example/wf/open?upn=u001.bXkgc2VjcmV0IGlk",
        ],
        [
            "https://t.hostnord.example/p?d=eyJhIjoxfQ.eyJtIjoiNzEifQ.Sfl_KxwRJ%2BSMeKKF2Q%3D%3D",
            "https://t.hostnord.example/p?d=eyJhIjoyfQ.eyJtIjoiOTkifQ.aB3dE5fG7hI9jK1lM3nO",
            "https://t.hostnord.example/p?d=eyJhIjozfQ.eyJtIjoiMTIifQ.q-W8e_R7t%2FY6u%2BI5o%3D",
            "https://t.hostnord.example/p?d=eyJhIjo0fQ.eyJtIjoiMDUifQ.ZZtop99aBcDeFgHiJkL",
        ],
        [
            "https://cdn.hostnord.example/charts/traffic-2027-01-04.png?w=600&h=80",
            "https://cdn.hostnord.example/charts/traffic-2027-01-05.png?w=600&h=80",
            "https://cdn.hostnord.example/charts/traffic-2027-01-06.png?w=600&h=80",
            "https://cdn.hostnord.example/charts/traffic-2028-12-31.png?w=300&h=8",
        ],
    ];
    for service in services {
        let mailbox = Mailbox::new();
        let [next, examples @ ..] = service;
        let of_day = |(address, day): (&str, i64)| with_picture(-24 * day, address);
        let examples: Vec<_> = examples.into_iter().zip(1..).map(of_day).collect();
        mailbox.approve(Act::Quiet, &examples);

        assert_quiet(&mailbox.deliver(&with_picture(1, next)), next);
    }
}

/// An id that looks like words is not known. Then the mail is seen once too
/// often, and never once too seldom.
#[test]
fn an_unknown_kind_of_id_keeps_the_mail_in_sight() {
    let mailbox = Mailbox::new();
    let address = |word: &str| format!("https://t.hostnord.example/open/{word}.gif");
    let examples = ["horse", "battery", "staple"].into_iter().zip(1..);
    let examples: Vec<_> = examples
        .map(|(word, day)| with_picture(-24 * day, &address(word)))
        .collect();
    mailbox.approve(Act::Quiet, &examples);

    let next = mailbox.deliver(&with_picture(1, &address("correct")));
    assert_refused(&next, Proven::HasOnlyKnownParts, "a new word");
}

/// Names of others are news. Three known ones do not make a fourth one known.
#[test]
fn a_foreign_name_in_a_sentence_is_a_new_sentence() {
    let mailbox = Mailbox::new();
    let access = |at, who: &str| {
        let text = format!(
            "Hello Alex,\n\n{who} opened the shared folder of the project on 4 January at 10:15.\
             \n\nYou receive this message because the folder is yours."
        );
        Mail::plain(at, "The shared folder was opened", &text)
    };
    let examples: Vec<_> = (1..7)
        .map(|day| access(-24 * day, ["Alex Novak", "Maria"][usize::from(day > 3)]))
        .collect();
    mailbox.approve(Act::Quiet, &examples);

    assert_quiet(&mailbox.deliver(&access(1, "Alex")), "the user");
    assert_quiet(&mailbox.deliver(&access(2, "Maria")), "seen before");
    let placement = mailbox.deliver(&access(3, "Somebody"));
    assert_ne!(placement.place, Place::Quiet);
    assert_eq!(
        placement.gate,
        Some(GateAnswer::Refused(Proven::HasOnlyKnownSentences))
    );
}
