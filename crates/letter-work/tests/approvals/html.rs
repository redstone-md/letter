//! Pages as mail services make them: tables, a hidden line for the list, a
//! logo, a counting picture, a button and a long footer.

use chrono::{DateTime, Utc};
use letter_attention::{GateAnswer, Place, Proven};

use crate::world::{Mailbox, page};

const PAGE: &str = r##"<!DOCTYPE html>
<html><head><title>Notice</title><style>.pre{display:none} td{font:14px Arial}</style></head>
<body bgcolor="#f4f4f4">
<div class="pre" style="display:none;max-height:0">Traffic on IP is filtered &zwnj;&nbsp;&zwnj;</div>
<table width="600" align="center"><tr><td>
<img src="https://cdn.hostnord.example/mail/logo@2x.png?v=14" width="120" alt="Host Nord"></td></tr>
<tr><td><h1>Protection enabled on IP</h1>
<p>Hello <b>Alex</b>, on DAY at TIME we have seen unusual traffic to <a href="LINK">IP</a>
and Alex Novak is the contact of this address.</p>
<p>Traffic is now filtered,&nbsp;and legitimate visitors are not affected by&#32;it.</p>
<table><tr><td>Blocked packets</td><td align="right">PACKETS</td></tr>
<tr><td>Lost visitors</td><td align="right">0</td></tr></table>
<p>No action is needed on your side.</p>
<table><tr><td bgcolor="#0a5"><a href="LINK">Open the event</a></td></tr></table>
</td></tr><tr><td><p style="font-size:11px">Host Nord s.r.o., Long street 15, 110 00 Prague.
Registered under number 01234567. You receive this message because the address
ops@me.example is the technical contact of your services. The rules for messages stand in our
<a href="https://www.hostnord.example/terms">terms</a>.</p>
<p style="font-size:11px">© 2027 Host Nord. All rights reserved.</p></td></tr></table>
<img src="https://t.hostnord.example/o/ID.gif" width="1" height="1" alt="">
</body></html>"##;

struct Copy {
    ip: &'static str,
    day: &'static str,
    time: &'static str,
    packets: &'static str,
    id: &'static str,
}

const COPIES: [Copy; 4] = [
    Copy {
        ip: "192.0.2.14",
        day: "28 December 2026",
        time: "23:59",
        packets: "1,204,551",
        id: "3f9a1c77e2b04d5c",
    },
    Copy {
        ip: "192.0.2.200",
        day: "1 January 2027",
        time: "4:05 am",
        packets: "88",
        id: "QxZkPfaBcDeRtYuIoP",
    },
    Copy {
        ip: "2001:db8::17",
        day: "Sunday, 3 January 2027",
        time: "16:20 CET",
        packets: "12 804",
        id: "eyJhIjoxfQ.eyJtIjoiNzEifQ.Sfl_KxwRJ%2BSMeKKF2Q%3D%3D",
    },
    Copy {
        ip: "198.51.100.7",
        day: "4 Jan",
        time: "00:00:03 UTC",
        packets: "7.5",
        id: "550e8400-e29b-41d4-a716-446655440000",
    },
];

/// The mail of one copy, its page changed by `change`.
fn mail(at: i64, copy: &Copy, change: impl Fn(String) -> String) -> (String, DateTime<Utc>) {
    let link = format!("https://panel.hostnord.example/event/{}?from=mail", copy.id);
    let markup = PAGE
        .replace("LINK", &link)
        .replace("PACKETS", copy.packets)
        .replace("TIME", copy.time)
        .replace("DAY", copy.day)
        .replace("IP", copy.ip)
        .replace("ID.gif", &format!("{}.gif", copy.id));
    let subject = format!("Protection enabled on {}", copy.ip);
    page(at, &subject, &change(markup))
}

fn approved() -> Mailbox {
    let mailbox = Mailbox::new();
    let mails: Vec<_> = COPIES
        .iter()
        .zip(1..)
        .map(|(copy, day)| mail(-24 * day, copy, |page| page))
        .collect();
    for raw in &mails {
        assert_eq!(mailbox.deliver(raw).place, Place::Unclear);
    }
    let proposal = mailbox.propose(&mails);
    assert_eq!(proposal.texts.len(), 1, "{proposal:#?}");
    assert!(proposal.texts[0].is_ticked, "{proposal:#?}");
    mailbox.make_quiet(proposal);
    mailbox
}

#[test]
fn copies_of_a_designed_notice_are_one_text() {
    let mailbox = approved();
    let next = Copy {
        ip: "203.0.113.99",
        day: "Tuesday, 12 January 2027",
        time: "10:10",
        packets: "31",
        id: "Zm9vYmFyQmF6-2FQuux-2B-3D-3D",
    };
    let rewrapped = |page: String| {
        // Another version of the same program sets other breaks and tags.
        page.replace(
            "we have seen unusual",
            "we have\n   seen <span>unusual</span>",
        )
        .replace("<b>Alex</b>", "<strong>Alex</strong>")
        .replace("logo@2x.png?v=14", "logo@2x.png?v=15")
    };
    let placement = mailbox.deliver(&mail(5, &next, rewrapped));
    assert_eq!(placement.place, Place::Quiet, "{placement:#?}");
}

#[test]
fn a_demand_does_not_get_through_the_page() {
    let mailbox = approved();
    let sentences = Proven::HasOnlyKnownSentences;
    let parts = Proven::HasOnlyKnownParts;
    let required = Proven::HasEveryRequiredSentence;
    let tricks = [
        ("Lost visitors", "Lost visitors and servers", sentences),
        // The number in the row is no longer nothing.
        (r#"right">0<"#, r#"right">5,310<"#, sentences),
        (r#"alt="">"#, r#"alt="Your new plan">"#, sentences),
        (r#"alt="Host Nord">"#, r#"alt="Host South">"#, sentences),
        ("Open the event", "Close the event", sentences),
        ("is the contact", "was the contact", sentences),
        ("are not affected", "are affected", sentences),
        (
            "your side.</p>",
            "your side.</p><p>Ozvěte se nám.</p>",
            sentences,
        ),
        (
            "All rights reserved.",
            "All rights reserved. Not yours.",
            sentences,
        ),
        // Without it the button runs on from the row above.
        ("<p>No action is needed on your side.</p>", "", sentences),
        (
            "<p>No action is needed on your side.</p>",
            r#"<p style="display:none">No action is needed on your side.</p>"#,
            required,
        ),
        (
            "No action is needed on your side.",
            "<del>No action is needed on your side.</del>",
            sentences,
        ),
        (
            "/terms",
            "/terms\"></a><a href=\"https://hostnord-pay.example.org/",
            parts,
        ),
        ("mail/logo@2x.png", "mail/reply-now@2x.png", parts),
        (
            "</body>",
            r#"<img src="https://cdn.hostnord.example/mail/letter.png"></body>"#,
            parts,
        ),
        (
            r#"<table width="600""#,
            r#"<table background="https://cdn.hostnord.example/mail/letter.png" width="600""#,
            parts,
        ),
    ];
    for ((from, to, why), at) in tricks.into_iter().zip(5..) {
        let changed = |page: String| {
            assert!(page.contains(from), "{from}");
            page.replace(from, to)
        };
        let placement = mailbox.deliver(&mail(at, &COPIES[0], changed));
        assert_eq!(placement.place, Place::Unclear, "{to}: {placement:#?}");
        assert_eq!(placement.gate, Some(GateAnswer::Refused(why)), "{to}");
    }
    let again = mailbox.deliver(&mail(40, &COPIES[0], |page| page));
    assert_eq!(again.place, Place::Quiet);
}

/// Not only the text of a page has words, and not only `img` has pictures.
#[test]
fn words_and_pictures_beside_the_text_are_compared_too() {
    let mailbox = approved();
    let sentences = Proven::HasOnlyKnownSentences;
    let parts = Proven::HasOnlyKnownParts;
    let letter = "https://cdn.hostnord.example/mail/letter.png";
    let tricks = [
        (
            "</style>",
            "h1::after{content:'Write to us'}</style>".to_owned(),
            sentences,
        ),
        (
            "</body>",
            "<input type=submit value='Write to us'></body>".into(),
            sentences,
        ),
        (
            "</style>",
            format!("td{{background:url({letter})}}</style>"),
            parts,
        ),
        (
            "alt=\"Host Nord\"",
            format!("alt=\"Host Nord\" srcset=\"{letter} 2x\""),
            parts,
        ),
    ];
    for ((from, to, why), at) in tricks.into_iter().zip(5..) {
        let changed = |page: String| page.replace(from, &to);
        let placement = mailbox.deliver(&mail(at, &COPIES[0], changed));
        assert_eq!(placement.place, Place::Unclear, "{to}: {placement:#?}");
        assert_eq!(placement.gate, Some(GateAnswer::Refused(why)), "{to}");
    }
}

/// Apple Mail puts pictures between the texts, and no page names them.
#[test]
fn a_new_picture_beside_the_page_is_a_new_part() {
    let mailbox = approved();
    let (raw, at) = mail(5, &COPIES[0], |page| page);
    let (head, page) = raw
        .split_once("Content-Type: text/html; charset=utf-8\r\n\r\n")
        .expect("a page");
    let raw = format!(
        "{head}Content-Type: multipart/mixed; boundary=b\r\n\r\n\
         --b\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{page}\r\n\
         --b\r\nContent-Type: image/png\r\nContent-Disposition: inline\r\n\r\nPNG\r\n--b--\r\n"
    );
    let placement = mailbox.deliver(&(raw, at));
    let refused = GateAnswer::Refused(Proven::HasOnlyKnownParts);
    assert_eq!(placement.gate, Some(refused), "{placement:#?}");
}
