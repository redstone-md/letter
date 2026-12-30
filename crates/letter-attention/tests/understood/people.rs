//! Known people and known organisations in words no list foresaw.

use letter_attention::{ObjectKind, Place, ReasonValue};
use letter_core::{Alternative, AlternativeKind, Attachment, Section, SectionKind};

use crate::{
    TODAY, assert_in_sight, at_once_or_soon, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const ANNA: &str = "anna@family.example";
const LANDLORD: &str = "petr.holy@home-rent.example";

fn from_known_person(text: &str) -> letter_attention::Placement {
    let mailbox = Mailbox::new(true);
    mailbox.wrote_to(LANDLORD, hour(0));
    mailbox.deliver(&Letter::new(LANDLORD, hour(TODAY), "Hello", text))
}

#[test]
fn a_mail_to_a_desk_makes_no_acquaintance_with_its_language() {
    let mailbox = Mailbox::new(true);
    let from = "billing@hoster-id.example";
    mailbox.wrote_to(from, hour(0));
    // Indonesian has no pack.
    let text = "Kami belum menerima pembayaran tagihan. Harap bayar sebelum 20 Februari, \
                jika tidak akses Anda akan kami putus.";
    let first = mailbox.deliver(&Letter::new(from, hour(TODAY), "Tagihan", text));
    assert_eq!(first.place, Place::Unclear, "{first:#?}");
    let is_foreign = |reason: &letter_attention::Reason| reason.value == ReasonValue::OtherLanguage;
    assert!(first.reasons.iter().any(is_foreign), "{first:#?}");
    assert_eq!(from_known_person(text).place, Place::Unclear);

    // German has a pack, only not one that may clear a mail.
    let german = "Guten Tag, die Notizen zu unserem Treffen liegen wie immer im Büro bereit.";
    let second = mailbox.deliver(&Letter::new(from, hour(TODAY + 1), "Notizen", german));
    assert_eq!(second.place, Place::Unclear, "{second:#?}");
    assert!(!second.reasons.iter().any(is_foreign), "{second:#?}");
}

/// A guess is no reason that the user can check.
#[test]
fn only_a_certain_language_is_called_foreign() {
    let is_foreign = |reason: &letter_attention::Reason| reason.value == ReasonValue::OtherLanguage;
    for text in [
        "Продам гараж, торг уместен, самовывоз.",
        "Иван, перезвони мне когда будет время, надо поговорить про дачу.",
        "SKU 4471, KX-200, Lötstation ZD-99, Bosch GSR",
    ] {
        let from = "somebody@new-shop.example";
        let mail = Letter::new(from, hour(TODAY), "Привет", text);
        let placement = Mailbox::new(true).deliver(&mail);
        assert_eq!(placement.place, Place::Unclear, "{text}: {placement:#?}");
        assert!(!placement.reasons.iter().any(is_foreign), "{placement:#?}");
    }
}

/// The other half: without a pack the user is told why Letter cannot help.
#[test]
fn a_mail_in_a_language_without_a_pack_is_called_foreign() {
    let is_foreign = |reason: &letter_attention::Reason| reason.value == ReasonValue::OtherLanguage;
    for text in [
        "Chúng tôi chưa nhận được khoản thanh toán của quý khách. Vui lòng thanh toán trước ngày \
         20 tháng 2 để tránh bị gián đoạn dịch vụ.",
        "我们尚未收到您的付款。请在二月二十日之前付款，否则我们将暂停您的服务。如有疑问，请与我们联系。",
        "لم نستلم دفعتك بعد. يرجى الدفع قبل العشرين من فبراير وإلا سنوقف الخدمة عن حسابك.",
    ] {
        let mail = Letter::new("office@new-shop.example", hour(TODAY), "2027", text);
        let placement = Mailbox::new(true).deliver(&mail);
        assert_eq!(placement.place, Place::Unclear, "{text}: {placement:#?}");
        assert!(placement.reasons.iter().any(is_foreign), "{placement:#?}");
    }
}

#[test]
fn a_short_thank_you_of_a_friend_is_ordinary() {
    for text in [
        "Ok, thanks!",
        "Спасибо!",
        "Дякую!",
        "Díky!",
        "OK",
        "If it does not rain we go to the lake.",
        "Pokud nebude pršet, půjdeme ven.",
    ] {
        let placement = from_known_person(text);
        assert_eq!(placement.place, Place::Ordinary, "{text}: {placement:#?}");
    }
    assert_eq!(
        from_known_person("Zadzwoń, jak będziesz mógł").place,
        Place::NeedsMe
    );
}

#[test]
fn everyday_demands_of_known_people_are_seen() {
    for text in [
        "The contract will not be extended after March. The agent wants to show it to buyers this \
         Thursday at 5.",
        "Hi, since this morning nobody can order anything on the site.",
        "We will cancel the order if the parts are not here on Wednesday.",
        "I talked to my wife. The offer stands until Friday.",
        "Гроші за січень ще не прийшли. Або сьогодні ввечері оплата, або шукаю інших мешканців.",
        "В доме не будет отопления и горячей воды 25 февраля.",
        "I will rent the flat to somebody else if the money is not here by Friday.",
        "Если деньги не поступят до пятницы, квартиру сдам другим.",
        "Якщо деталі не приїдуть у середу, скасую замовлення.",
        "Jestli peníze nedorazí do pátku, pronajmu byt někomu jinému.",
        "Petr má horečku a leží v kanceláři školy. Je potřeba, aby si pro něj někdo přišel.",
    ] {
        assert_in_sight(&from_known_person(text), text);
    }
}

#[test]
fn a_known_office_that_names_a_day_is_not_ordinary() {
    let office = "sekretariat@office-one.example";
    for text in [
        "Рассмотрение дела с вашим участием назначено на 24 февраля 2027 г. в 10:30. Явка \
         обязательна.",
        "20 лютого 2027 року розпочнеться документальна перевірка вашої діяльності. Забезпечте \
         присутність відповідальної особи.",
        // No list has words for these.
        "The surveyors will walk through the garden on 24 February 2027.",
        "Komise projde sklepy domu dne 24. února 2027.",
    ] {
        let mailbox = Mailbox::new(true);
        knows(&mailbox, office);
        let placement = mailbox.deliver(&Letter::new(office, hour(TODAY), "Information", text));
        assert_in_sight(&placement, text);
    }
}

fn replied(own: &str, quote: &str) -> Letter {
    let mut letter = Letter::new(ANNA, hour(TODAY), "Re: Trip", "");
    let text = format!("{own}{quote}");
    let mut html = Alternative::whole(AlternativeKind::Html, &text);
    let part = |kind, start, end| Section { kind, start, end };
    html.sections = vec![
        part(SectionKind::Newest, 0, own.len()),
        part(SectionKind::Quoted, own.len(), text.len()),
    ];
    letter.content.alternatives = vec![html];
    letter
}

#[test]
fn answers_between_the_lines_of_the_quotation_are_announced() {
    let quote = "When do we start?\nNo, can you please send me the passport first?\n";
    for own in [
        "Hi, my answers are below in red.\n",
        "Привет, ответила красным в тексте.\n",
        "Привіт, відповіді нижче червоним.\n",
        "Ahoj, odpovědi jsou níže červeně.\n",
        "",
    ] {
        let mailbox = Mailbox::new(true);
        let sent = mailbox.wrote_to(ANNA, hour(1));
        let placement = mailbox.deliver(&replied(own, quote).answering(&sent));
        assert_in_sight(&placement, own);
        let stands = ReasonValue::StandsIn(SectionKind::Quoted);
        let reasons = &placement.reasons;
        assert!(
            reasons.iter().any(|reason| reason.value == stands),
            "{own}: {reasons:#?}"
        );
    }
    let mailbox = Mailbox::new(true);
    let sent = mailbox.wrote_to(ANNA, hour(1));
    let plain = replied("Hi, that sounds good, we will be there.\n", quote).answering(&sent);
    assert_eq!(mailbox.deliver(&plain).place, Place::Ordinary);
}

fn with_picture(at: i64, size: u64, is_embedded: bool) -> Letter {
    let place = ["post", "a messenger", "the porter", "the office"]
        [usize::try_from(at % 4).expect("small")];
    let text = format!("Hi Alex, this came for you by {place} today. Anna");
    let mut letter = Letter::new(ANNA, hour(at), "For you", &text);
    let picture = Attachment {
        name: "letter.jpg".into(),
        size,
        media_type: "image/jpeg".into(),
    };
    if is_embedded {
        letter.content.embedded.push(picture);
    } else {
        letter.content.attachments.push(picture);
    }
    letter
}

#[test]
fn a_photograph_with_little_text_beside_it_is_the_message() {
    for is_embedded in [true, false] {
        let mailbox = Mailbox::new(true);
        mailbox.wrote_to(ANNA, hour(0));
        let logo = with_picture(TODAY, 2_400, is_embedded);
        let placement = mailbox.deliver(&logo);
        assert_eq!(placement.place, Place::Ordinary, "{placement:#?}");
        let letter = with_picture(TODAY + 1, 840_000, is_embedded);
        assert_in_sight(&mailbox.deliver(&letter), "photograph");
        // The same file again is the picture below her name.
        let again = with_picture(TODAY + 2, 840_000, is_embedded);
        assert_eq!(mailbox.deliver(&again).place, Place::Ordinary);
        let other = with_picture(TODAY + 3, 910_000, is_embedded);
        assert_in_sight(&mailbox.deliver(&other), "another photograph");
    }
}

#[test]
fn a_letter_about_an_own_server_is_found_among_the_spam() {
    for (from, text) in [
        (
            "noc@neuhost-de.example",
            "Guten Tag, der Server web-1 wird am 16. Februar vom Netz getrennt, wenn wir keine \
             Antwort erhalten.",
        ),
        (
            "noc@newhost-en.example",
            "Hi, web-1 has been hammering our name servers since midnight and we are about to \
             drop its traffic.",
        ),
    ] {
        let mailbox = Mailbox::new(true);
        let mut letter = Letter::new(from, hour(TODAY), "web-1", text);
        letter.is_in_spam_folder = true;
        let placement = mailbox.deliver(&letter);
        assert_in_sight(&placement, text);
        assert!(at_once_or_soon(&placement), "{placement:#?}");
        let names = |reason: &letter_attention::Reason| matches!(&reason.value, ReasonValue::Names(it) if it.kind == ObjectKind::Host);
        assert!(placement.reasons.iter().any(names));
    }
    // Advertising stays where it is.
    let mailbox = Mailbox::new(true);
    let text = "Hello, we can bring your website to the first page. Our prices are the lowest.";
    let mut offer = Letter::new("mia@first-page.example", hour(TODAY), "Offer", text);
    offer.is_in_spam_folder = true;
    assert_eq!(mailbox.deliver(&offer).place, Place::Spam);
}
