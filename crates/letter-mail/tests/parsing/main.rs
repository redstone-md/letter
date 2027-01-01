//! What the parser reads from messages, also from broken and hostile ones.

mod calendar;
mod elements;
mod headers;
mod hostile;
mod latin;
mod overlooked;
mod protected;
mod sections;
mod text;

use letter_core::{Alternative, AlternativeKind};
use letter_mail::{IncomingMessage, MimeParser, ReadStage};

fn parse(raw: impl AsRef<[u8]>) -> IncomingMessage {
    MimeParser
        .parse(raw.as_ref(), None, ReadStage::Complete)
        .expect("a message")
}

/// A message with one part, whose headers go on after the first two.
fn message(kind: &str, body: impl AsRef<[u8]>) -> IncomingMessage {
    let head = format!(
        "From: ann@example.com\r\nMessage-ID: <1@example.com>\r\nContent-Type: {kind}\r\n\r\n"
    );
    parse([head.as_bytes(), body.as_ref()].concat())
}

fn html(body: &str) -> Alternative {
    alternative(
        &message("text/html; charset=utf-8", body),
        AlternativeKind::Html,
    )
    .clone()
}

fn alternative(message: &IncomingMessage, kind: AlternativeKind) -> &Alternative {
    message.content.alternative(kind).expect("this version")
}

/// The parts of a multipart body with the boundary `b`.
fn parts(parts: &[&str]) -> String {
    let parts: String = parts
        .iter()
        .map(|part| format!("--b\r\n{part}\r\n"))
        .collect();
    format!("{parts}--b--\r\n")
}
