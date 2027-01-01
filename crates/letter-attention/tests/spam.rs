//! Spam that nobody taught Letter about, and honest mail that looks like it.
//! All mail is invented.

#[path = "memory/history.rs"]
mod history;
#[path = "memory/ledger.rs"]
mod ledger;
#[path = "spam/mailbox.rs"]
mod mailbox;

use letter_attention::{Act, AlertSort, Offer, Place, ReasonValue, Rule, SpamSign};

use mailbox::{Mail, Mailbox};

const LAMP: &str = "<a href='https://bright-lamp.example/a'><img src='https://bright-lamp.example/1.jpg'></a>\
    <a href='https://bright-lamp.example/b'><img src='https://bright-lamp.example/2.jpg'></a>\
    <p>LED headlamp, 70 % off today only. Order now.</p>";

fn mail() -> Mail<'static> {
    Mail::default()
}

fn campaign() -> Mail<'static> {
    Mail {
        from: "Headlamp Pro <ibqyqx@some-panel.example>",
        to: "office@other-shop.example",
        subject: "Bright in every weather",
        html: LAMP,
        ..mail()
    }
}

#[test]
fn spam_stands_under_spam_from_the_first_day() {
    for spam in [
        Mail {
            from: "2026 INFORMATION <accounts@brick-works.example>",
            to: "Recipients <accounts@brick-works.example>",
            reply_to: "grants@gift-fund.example",
            subject: "ODPOVED",
            text: "Dobr? den,\njsem investor a filantrop. Rozhodl jsem se darovat 1 000 000 EUR \
                p?ti n?hodn? vybran?m lidem. Kontaktujte n?s co nejd??ve.",
            ..mail()
        },
        campaign(),
        Mail {
            from: "Garden Hose <uqlyvfxx@green-yard.example>",
            to: "marta.novak@bakery.example",
            subject: "It grows to three times its length",
            html: "<a href='https://green-yard.example/x'><img src='https://green-yard.example/1.png'></a>",
            ..mail()
        },
        // A plain address, but the name has nothing to do with it.
        Mail {
            from: "Premium 3-Piece KnifeSet <info@some-panel.example>",
            ..campaign()
        },
        Mail {
            from: "ops.example Mail Support <admin@tiny-host.example>",
            subject: "Your mailbox is full",
            text: "Your mailbox storage is full. Verify your account within 24 hours or your mailbox \
                will be deactivated: https://login-check.example/ops",
            ..mail()
        },
        Mail {
            from: "me@ops.example <wkzjqvx@free-post.example>",
            subject: "I recorded you",
            text: "I have full access to your device and recorded you through your camera. Send 900 \
                USD in bitcoin to bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq within 48 hours.",
            ..mail()
        },
        Mail {
            from: "Growth Team <rank@gmail.com>",
            to: "Recipients <rank@gmail.com>",
            subject: "First page of Google",
            text: "We can put your website on the first page of Google. Reply for our SEO packages.",
            ..mail()
        },
    ] {
        let placement = Mailbox::new().judge(&spam);
        assert_eq!(
            placement.place,
            Place::Spam,
            "{}: {placement:#?}",
            spam.subject
        );
        assert!(placement.alert.is_none(), "{}", spam.subject);
        let is_sign = |value: &ReasonValue| matches!(value, ReasonValue::SpamSign(_));
        let signs = placement.reasons.iter().filter(|it| is_sign(&it.value));
        assert!(signs.count() >= 2, "{}", spam.subject);
    }
}

#[test]
fn honest_mail_that_looks_like_it_stays_in_sight() {
    let many = "photos and text ".repeat(30);
    for honest in [
        // A shop with pictures only, for the user.
        Mail {
            from: "Shoe Store <news@shoe-store.example>",
            subject: "Autumn sale",
            html: "<a href='https://shoe-store.example/a'><img src='https://img.example/1.jpg'></a>",
            ..mail()
        },
        // A person who writes through a hidden copy.
        Mail {
            from: "Petra Lind <petra.lind@school.example>",
            to: "petra.lind@school.example",
            subject: "Parents' evening",
            text: "Dear parents, we meet on Thursday at six.",
            ..mail()
        },
        // Letters that a program lost, and an answer to another address.
        Mail {
            from: "Jan Dvorak <jan@workshop.example>",
            reply_to: "office@workshop-two.example",
            subject: "Popt?vka",
            text: "Dobr? den, m?te je?t? voln? term?n na opravu st?echy? D?kuji, Jan",
            ..mail()
        },
        // A provider whose addresses are numbers.
        Mail {
            from: "Host Nord <b7f3a9c2e1@mailer.host-nord.example>",
            subject: "Your server will be suspended",
            text: "Your server will be suspended on 20 February 2027 because the invoice is not paid.",
            ..mail()
        },
        Mail {
            from: "Anna Berg <anna@gmail.com>",
            subject: "Loan of the projector",
            text: "Hi, could you lend me the projector on Friday? I will bring it back on Monday.",
            ..mail()
        },
        // An office with its initials for an address.
        Mail {
            from: "Regional Health Office <khsjmk@khsbrno.example>",
            subject: "Your well",
            text: "The water is not fit for babies. The report: https://www.khsbrno.example/a",
            ..mail()
        },
        // A club that hides its list, with its program in a picture.
        Mail {
            from: "Hill Rowing Club <jvlcek@hillrowing.example>",
            to: "board@valley-club.example",
            subject: "Our dinner",
            html: "<a href='https://hillrowing.example/a'><img src='https://hillrowing.example/1.jpg'></a>",
            ..mail()
        },
        // A prize for an address that the user gave up.
        Mail {
            from: "Chamber of Crafts <awards@craft-chamber.example>",
            to: "joinery@old-site.example",
            subject: "Craftsman of the year",
            text: "Your workshop was selected as the winner. Will you come on 21 January?",
            ..mail()
        },
        Mail {
            from: "Vera Stone <vera.stone@gmail.com>",
            subject: "Aunt Ruth has died",
            text: "The notary says part of the inheritance is yours, 1.2 million. Call me, please.",
            ..mail()
        },
        // The booking service of a clinic has a domain of its own.
        Mail {
            from: "Clinic <desk@clinic-nord.example>",
            subject: "Your prescription",
            text: "Your prescription for Viagra is ready: https://patient-portal.example/a",
            ..mail()
        },
        Mail {
            from: "Local News <paper@town.example>",
            to: "readers@town.example",
            subject: "Lottery winner found",
            text: many.as_str(),
            ..mail()
        },
    ] {
        let placement = Mailbox::new().judge(&honest);
        assert_ne!(
            placement.place,
            Place::Spam,
            "{}: {placement:#?}",
            honest.subject
        );
    }
}

#[test]
fn whom_the_user_knows_or_calls_wanted_sends_no_spam() {
    let mailbox = Mailbox::new();
    mailbox.wrote_to("ibqyqx@some-panel.example");
    assert_ne!(mailbox.judge(&campaign()).place, Place::Spam);

    let next = Mail {
        subject: "Your order is on its way",
        ..campaign()
    };
    let mailbox = Mailbox::new();
    assert_eq!(mailbox.judge(&next).place, Place::Spam);
    mailbox.decide(&campaign(), Act::NotSpam);
    assert_ne!(mailbox.judge(&next).place, Place::Spam);
}

/// It names games and a code, and wants nothing but the alert.
#[test]
fn a_code_from_a_bait_does_not_ring() {
    let text = "481516 is your login code.";
    let code = Mail {
        from: "Luck House <anna@luck-house.example>",
        subject: "481516 is your code",
        text,
        ..mail()
    };
    let rings = |mail: &Mail| {
        let alert = Mailbox::new().judge(mail).alert;
        alert.is_some_and(|it| it.sort == AlertSort::AtOnce)
    };
    assert!(rings(&code));
    let text = format!("{text} Casino bonus: 100 free spins for you.");
    assert!(!rings(&Mail {
        text: &text,
        ..code
    }));
}

#[test]
fn mail_for_an_address_that_leads_to_the_user_is_for_him() {
    let mut mailbox = Mailbox::new();
    mailbox.reached_under = vec!["office@other-shop.example".into()];
    let placement = mailbox.judge(&campaign());
    let sign = ReasonValue::SpamSign(SpamSign::ToSomebodyElse);
    assert!(placement.reasons.iter().all(|it| it.value != sign));
}

#[test]
fn one_mark_catches_the_next_mail_of_a_campaign() {
    let next = Mail {
        from: "Headlamp Pro <sales@lamp-new.example>",
        subject: "Something new",
        html: "<a href='https://lamp-new.example/a'><img src='https://lamp-new.example/1.jpg'></a>",
        ..mail()
    };
    let mut mailbox = Mailbox::new();
    assert_ne!(mailbox.judge(&next).place, Place::Spam);
    mailbox.is_like_marked = true;
    let placement = mailbox.judge(&next);
    assert_eq!(placement.place, Place::Spam);
    assert_eq!(placement.reasons[0].rule, Rule::Spam);
    // The name alone is no proof: somebody else may bear it.
    let person = Mail {
        from: "Headlamp Pro <sales@lamp-new.example>",
        text: "Hello, when may I call you about the order of last week?",
        ..mail()
    };
    assert_ne!(mailbox.judge(&person).place, Place::Spam);
}

#[test]
fn a_threat_in_spam_opens_no_case_and_one_of_a_provider_does() {
    let threat = "Your account will be suspended on 20 February 2027. Verify your account now.";
    let honest = Mail {
        from: "Host Nord <support@host-nord.example>",
        subject: "Your account",
        text: threat,
        ..mail()
    };
    let mailbox = Mailbox::new();
    mailbox.knows(&honest);
    let placement = mailbox.judge(&honest);
    assert_eq!(placement.place, Place::NeedsMe, "{placement:#?}");
    assert!(
        placement
            .alert
            .is_some_and(|it| it.sort != AlertSort::Digest)
    );

    // Somebody else may have his account now.
    let broken_into = Mail {
        text: "I recorded you through your webcam. Send 900 EUR in bitcoin within 24 hours to \
            bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq or your account will be closed.",
        ..honest
    };
    let placement = mailbox.judge(&broken_into);
    assert_eq!(placement.place, Place::NeedsMe, "{placement:#?}");
    let warns = ReasonValue::SpamSign(SpamSign::Offer(Offer::Blackmail));
    assert!(placement.reasons.iter().any(|it| it.value == warns));

    let bait = Mail {
        from: "Webmail 2027 <wkzjqvx@free-post.example>",
        to: "somebody@bakery.example",
        text: &format!("{threat} https://check.example/a"),
        ..honest
    };
    assert_eq!(Mailbox::new().judge(&bait).place, Place::Spam);
}
