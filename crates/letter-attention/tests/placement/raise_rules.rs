//! The raise rules one by one (5.3).

use letter_attention::{
    AlertCause, AlertSort, FoundIn, Place, ReasonValue, Rule, Standing, UnclearGroup,
};
use letter_core::{DeliveryFailure, Gap, SectionKind};

use crate::{
    mail::{HOST, Mail, hour},
    world::{FRIEND, KNOWN, World, raises, says},
};

const MIRA: &str = "mira@firm.example";
const SHOP: &str = "news@shop.example";

#[test]
fn a_question_of_a_known_person_is_a_case_and_the_rest_is_ordinary() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);

    let asks = world.deliver(&Mail::new(MIRA, hour(0), "Friday", "Does Friday suit you?"));
    assert_eq!(asks.place, Place::NeedsMe);
    assert_eq!(asks.reasons[0].value, ReasonValue::AsksQuestion);
    assert!(says(
        &asks.reasons,
        Rule::KnownPerson,
        &ReasonValue::TimesWritten(14)
    ));
    assert_eq!(asks.alert.map(|alert| alert.sort), Some(AlertSort::Digest));

    let wants = world.deliver(&Mail::new(
        MIRA,
        hour(1),
        "Passport",
        "Please send us a copy.",
    ));
    assert_eq!(wants.reasons[0].value, ReasonValue::AsksFor);

    let tells = world.deliver(&Mail::new(MIRA, hour(1), "Photos", "Here they are."));
    assert_eq!(tells.place, Place::Ordinary);

    world.knows(MIRA, Standing::NotConfirmed, FRIEND);
    let unsure = world.deliver(&Mail::new(MIRA, hour(2), "Photos", "Here they are."));
    assert_eq!(unsure.place, Place::Unclear);
    assert_eq!(unsure.reasons[0].value, ReasonValue::SenderNotConfirmed);
}

#[test]
fn an_answer_to_my_mail_counts_on_any_account_when_it_asks() {
    let world = World::new();
    let sent = Mail::sent("new@firm.example", hour(0), "offer");
    let answer = |at, text| {
        let mut mail = Mail::new("new@firm.example", hour(at), "Re: offer", text).answering(&sent);
        mail.account = "other@me.example";
        mail
    };
    let asks = world.deliver(&answer(1, "Could it be cheaper?"));
    assert_eq!(asks.place, Place::NeedsMe);
    assert_eq!(asks.reasons[0].value, ReasonValue::AnswerTo(hour(0)));

    let thanks = world.deliver(
        &Mail::new("b@firm.example", hour(2), "Re: offer", "Thanks.").answering(&Mail::sent(
            "b@firm.example",
            hour(1),
            "offer",
        )),
    );
    assert_eq!(thanks.place, Place::Ordinary);
    assert_eq!(
        thanks.alert.map(|alert| alert.sort),
        Some(AlertSort::Digest)
    );
}

/// Urgent words of strangers who write to thousands need a second sign.
#[test]
fn bulk_mail_with_urgent_words_stays_on_one_line() {
    let world = World::new();
    let place = |text: &str| world.deliver(&Mail::new(SHOP, hour(0), "Sale", text).bulk());

    let advert = place("The offer expires soon.");
    assert_eq!(advert.place, Place::Unclear);
    assert_eq!(advert.group, Some(UnclearGroup::UrgentBulk));
    for text in [
        "The offer expires within 24 hours.",
        "Access to web-1 expires.",
        "The contract for your server expires.",
    ] {
        let counted = place(text);
        assert_eq!(
            (counted.place, &counted.group),
            (Place::Unclear, &None),
            "{text}"
        );
        assert!(raises(&counted, Rule::Loss));
    }
    assert_eq!(place("New shoes are here.").place, Place::Ordinary);
}

#[test]
fn a_bounce_counts_for_mail_i_sent() {
    let world = World::new();
    let sent = Mail::sent("x@firm.example", hour(0), "offer");
    let mut bounce = Mail::new("mailer-daemon@mx.example", hour(1), "Undelivered", "Sorry.");
    bounce.content.failure = Some(DeliveryFailure {
        message_id: sent.content.message_id.clone(),
        recipient: Some("x@firm.example".into()),
        status: "5.1.1".into(),
        explanation: "unknown address".into(),
    });
    let forged = world.deliver(&bounce);
    assert_eq!(forged.place, Place::Unclear);

    bounce.content.message_id = Some("second@mx.example".into());
    let mine = world.deliver(&bounce.answering(&sent));
    assert_eq!(mine.place, Place::NeedsMe);
    let alert = mine.alert.expect("an alert");
    assert_eq!(
        (alert.sort, alert.cause),
        (AlertSort::AtOnce, AlertCause::SendingFailed)
    );
}

#[test]
fn what_was_not_read_is_never_ordinary() {
    let world = World::new();
    world.knows(MIRA, Standing::Proven, FRIEND);
    world.knows(SHOP, Standing::Proven, KNOWN);
    let offer = Mail::new(MIRA, hour(0), "Offer", "See attachment.")
        .file("offer.pdf", "application/pdf")
        .file("smime.p7s", "application/pkcs7-signature");
    let placement = world.deliver(&offer);
    assert_eq!(placement.place, Place::Unclear);
    let gap = ReasonValue::NotRead(Gap::File("offer.pdf".into()));
    assert_eq!(placement.reasons[0].value, gap);

    let text = format!(
        "{} The locked door was the topic.",
        "We met on Monday. ".repeat(20)
    );
    let quoted =
        Mail::new(MIRA, hour(1), "Minutes", &text).section_from("The locked", SectionKind::Quoted);
    let placement = world.deliver(&quoted);
    assert_eq!(placement.place, Place::Unclear);
    assert_eq!(
        placement.reasons[0].value,
        ReasonValue::StandsIn(SectionKind::Quoted)
    );

    let mut headers = Mail::new(SHOP, hour(2), "Your order", "");
    headers.content.alternatives.clear();
    headers.content.gaps.push(Gap::TextMissing);
    assert_eq!(world.deliver(&headers).place, Place::Unclear);
}

#[test]
fn real_mail_is_found_in_the_spam_folder_of_the_provider() {
    let world = World::new();
    let mut ticket = Mail::new(HOST, hour(0), "Complaint", "The server will be suspended.");
    let mut lure = Mail::new("win@prize.example", hour(1), "You won", "Take it now.");
    for mail in [&mut ticket, &mut lure] {
        mail.found_in = FoundIn::Spam;
    }
    let placement = world.deliver(&ticket);
    assert_eq!(placement.place, Place::NeedsMe);
    assert!(says(
        &placement.reasons,
        Rule::Spam,
        &ReasonValue::FoundInSpam
    ));
    assert_eq!(world.deliver(&lure).place, Place::Spam);
}

/// The first days would otherwise be one row for each kind of notice.
#[test]
fn new_texts_are_folded_while_the_history_is_short() {
    let world = World::new();
    *world.history.read_back_to.lock().expect("history") = Some(hour(-24 * 10));
    let notice = world.deliver(&Mail::new(HOST, hour(0), "Notice", "web-1 was restarted."));
    assert!(matches!(notice.group, Some(UnclearGroup::FirstSeen(_))));

    let ticket = Mail::new(HOST, hour(1), "Complaint", "web-1 will be suspended.");
    assert_eq!(world.deliver(&ticket).place, Place::NeedsMe);
}
