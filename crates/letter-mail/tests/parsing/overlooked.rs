//! Words that once were taken for a quote, a signature or nothing at all.
//! A demand that is not in the newest text raises no alert.

use letter_core::{Alternative, AlternativeKind, Gap, SectionKind};
use letter_mail::{MimeParser, ReadStage};

use super::{alternative, html, message, parse, parts};

fn newest(text: &Alternative) -> String {
    let pieces: Vec<_> = text
        .pieces(SectionKind::Newest)
        .map(|(_, piece)| piece.trim())
        .collect();
    pieces.join("|")
}

fn newest_of(subject: &str, body: &str) -> String {
    let raw = format!("From: ann@example.com\r\nSubject: {subject}\r\n\r\n{body}");
    newest(alternative(&parse(raw), AlternativeKind::Plain))
}

#[test]
fn lines_that_look_like_a_copied_head_do_not_end_the_notice() {
    let work = "Work on your server.\nFrom: 5 January 02:00\nTo: 5 January 04:00\nDate: fixed\n\
                Move your data before or it will be lost.";
    assert_eq!(newest_of("Re: Maintenance", work), work);

    let complaint = "We received this:\nFrom: x@example.net\nDate: Monday\nSubject: Attack\n\n\
                     Port scan.\n\nAnswer within 24 hours or we lock the server.";
    assert_eq!(newest_of("Abuse report", complaint), complaint);
    assert_eq!(
        newest_of("Re: Abuse report", complaint),
        "We received this:"
    );
}

#[test]
fn a_demand_above_a_quote_is_not_its_introduction() {
    for (demand, rest) in [
        (
            "Hello.\n\nPlease pay by 15 January.",
            "\nBob wrote:\n> Why?",
        ),
        (
            "Hello.\n\nSend the logs by 15 January to abuse@example.com:",
            "\n> line 1",
        ),
    ] {
        assert_eq!(newest_of("Re: x", &format!("{demand}{rest}")), demand);
    }
    let wrapped = "Так.\n\nпн, 3 бер. 2026 р.\nАнна пише:\n> Коли?";
    assert_eq!(newest_of("Re: x", wrapped), "Так.");
}

#[test]
fn two_dashes_above_a_demand_are_only_a_line() {
    for body in [
        "Ticket 42\n--\nYour server will be locked in 24 hours.\nAnswer now.",
        "Ticket 42\n--\nDear customer,\nyour server will be locked",
    ] {
        assert_eq!(newest_of("Ticket", body), body);
    }
    let demand = "<p>Your server will be locked in 24 hours</p>".repeat(60);
    let unclosed = html(&format!(
        "<p>Hello</p><div class=signature>Ann<div>{demand}</div>"
    ));
    assert!(newest(&unclosed).contains("will be locked"));
}

#[test]
fn an_answer_between_quotes_is_new_and_the_text_below_a_head_is_not() {
    let quote = "<blockquote class=gmail_quote style='border-left:1px solid'>";
    let gmail = html(&format!(
        "<div class=gmail_quote><div>On Mon, 3 Jan 2026 Bob wrote:</div>{quote}Is it?</blockquote>
         <div>No, pay by 15 January.</div>{quote}And?</blockquote><div>Never.</div></div>"
    ));
    assert_eq!(newest(&gmail), "No, pay by 15 January.|Never.");

    let thunderbird = html(
        "<p>Look</p><div class=moz-forward-container><blockquote type=cite>Why?</blockquote>
         <p>Your server is locked</p></div>",
    );
    assert_eq!(newest(&thunderbird), "Look");

    let outlook = html(
        "<p>Agreed.</p><hr><div id=divRplyFwdMsg><b>From:</b> Bob<br><b>Sent:</b> Monday<br>
         <b>To:</b> Ann<br><b>Subject:</b> x</div><div>Answer within 24 hours</div>",
    );
    assert_eq!(newest(&outlook), "Agreed.");
}

#[test]
fn text_that_browsers_show_is_read() {
    for page in [
        "<p>Hello<p style='display:none;display:block'>Server locked",
        "<p>Hello<!-- x --!><p>Server locked<!-- y -->",
        "<p>Hello<div style='visibility:hidden'>No<p style='visibility:visible'>Server locked</div>",
        "<style media=print>.a{display:none}</style><p>Hello<p class=a>Server locked",
    ] {
        assert_eq!(html(page).text, "Hello\n\nServer locked", "{page}");
    }
    let hidden = html("<p>Hello<div style='visibility:hidden'><img src=a.png>No</div>");
    assert_eq!((hidden.text.as_str(), hidden.pictures.len()), ("Hello", 0));
}

#[test]
fn text_that_was_never_encoded_is_read_as_written() {
    let base64 = "text/plain\r\nContent-Transfer-Encoding: base64";
    let encoded = "WW91ciBzZXJ2ZXIgaXMgbG9ja2Vk";
    for (body, text) in [
        ("Your server is locked".to_owned(), "Your server is locked"),
        (
            format!("{encoded}\r\n\r\n____\r\nSent by a list\r\n"),
            "Your server is locked\n____\nSent by a list",
        ),
    ] {
        let read = message(base64, body);
        assert_eq!(read.body, text);
        assert_eq!(read.content.gaps, []);
    }
    let damaged = message(base64, format!("{}*", &encoded[1..]));
    assert_eq!(damaged.content.gaps, [Gap::Unreadable]);
}

#[test]
fn text_without_the_blank_line_above_it_is_not_lost() {
    let whole = parse("From: ann@example.com\r\nSubject: Hi\r\nYour server is locked\r\n");
    let part = message(
        "multipart/mixed; boundary=b",
        "--b\r\nYour server is locked\r\n--b--\r\n",
    );
    let old_line_ends = parse("From: ann@example.com\rSubject: Hi\r\rYour server is locked");
    for broken in [whole, part, old_line_ends] {
        assert!(broken.body.contains("Your server is locked"));
        assert_eq!(broken.content.gaps, [Gap::Unreadable]);
    }
    let empty = parse("From: ann@example.com\r\nSubject: Call me\r\n");
    assert!(empty.content.gaps.is_empty() && empty.body.is_empty());
}

#[test]
fn a_letter_that_is_a_picture_was_not_read() {
    let page = "Content-Type: text/html\r\n\r\n<img src=\"cid:1@x\">";
    let scan = "Content-Type: image/png; name=scan.png\r\nContent-ID: <1@x>\r\n\r\nPNG";
    let content = message("multipart/related; boundary=b", parts(&[page, scan])).content;
    assert_eq!(content.gaps, [Gap::File("scan.png".into())]);
    // It is no attachment, yet the rules have to know of it.
    assert!(content.attachments.is_empty());
    let shown = &content.embedded[0];
    let described = (shown.name.as_str(), shown.size, shown.media_type.as_str());
    assert_eq!(described, ("scan.png", 3, "image/png"));
}

/// Apple Mail puts pictures and sounds between the texts, without a name in the
/// page. Those that nobody shows are files.
#[test]
fn media_between_the_texts_that_no_page_shows_are_files() {
    let picture =
        "Content-Type: image/png; name=scan.png\r\nContent-Disposition: inline\r\n\r\nPNG";
    let unnamed = "Content-Type: image/jpeg\r\n\r\nJPG";
    let sound = "Content-Type: audio/mpeg; name=call.mp3\r\nContent-Disposition: inline\r\n\r\nMP3";
    let shown =
        "Content-Type: image/png\r\nContent-ID: <1@x>\r\nContent-Disposition: inline\r\n\r\nGIF";
    for text in [
        "Content-Type: text/plain\r\n\r\nHello",
        "Content-Type: text/html\r\n\r\n<p>Hello<img src='cid:1@x'>",
    ] {
        let is_page = text.contains("html");
        let body = parts(&[text, picture, unnamed, shown, sound]);
        let raw = format!(
            "From: ann@example.com\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n{body}"
        );
        let files = parse(&raw).content.attachments;
        let kinds: Vec<_> = files.iter().map(|file| file.media_type.as_str()).collect();
        let mut expected = vec!["image/png", "image/jpeg", "image/png", "audio/mpeg"];
        if is_page {
            expected.remove(2);
        }
        assert_eq!(kinds, expected);
        for (index, file) in files.iter().enumerate() {
            let saved = MimeParser.attached_file(raw.as_bytes(), index);
            let saved = saved.expect("the file");
            assert_eq!((&saved.name, saved.data.len()), (&file.name, 3));
        }
        assert_eq!(files.last().expect("a file").name, "call.mp3");
    }
}

#[test]
fn a_clock_that_was_not_set_does_not_hide_a_new_message() {
    let raw = "Received: from a by b; Mon, 28 Dec 2026 10:00:00 +0000\r\nFrom: ann@example.com\r\n\
               Date: Thu, 1 Jan 1970 00:00:10 +0000\r\nAuto-Submitted:\r\n\r\nDisk failed";
    let alarm = parse(raw);
    assert_eq!(Some(alarm.sent_at), alarm.arrival.at);
    assert!(alarm.content.written_at.is_some());
    // An empty header must not turn a message into an automatic answer.
    assert_eq!(alarm.content.auto_submitted, None);

    // Imported mail keeps its place.
    let old = "From: ann@example.com\r\nDate: Thu, 1 Jan 2015 00:00:10 +0000\r\n\r\nHi";
    let imported = MimeParser
        .parse(old.as_bytes(), alarm.arrival.at, ReadStage::Complete)
        .expect("a message");
    assert_eq!(Some(imported.sent_at), imported.content.written_at);
}

#[test]
fn every_calendar_of_a_part_is_read() {
    let calendar = |uid: &str| {
        format!(
            "BEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:{uid}\r\n\
             DTSTART:20270107T100000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    };
    let both = message("text/calendar", calendar("1") + &calendar("2"));
    assert_eq!(both.content.calendar.len(), 2);
    assert!(both.content.gaps.is_empty());
}
