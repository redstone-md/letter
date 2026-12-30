//! Text of attached files: read apart from the program, stopped in time,
//! found by the search, and seen by the analysis.

mod files;
mod mail;

use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::time::Duration;

use files::{empty_pdf, pdf};
use letter_mail::{DocumentLimits, DocumentReader, DocumentState};

fn helper() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_letter-document-reader"))
}

fn state_of(file: &[u8]) -> DocumentState {
    let read = DocumentReader::new(helper(), Vec::new()).read(file);
    read.expect("a helper").state
}

#[test]
fn the_text_of_a_file_is_read() {
    let read =
        DocumentReader::new(helper(), Vec::new()).read(&pdf("Your domain ends on 7 January"));

    let read = read.expect("a helper");
    assert_eq!(read.state, DocumentState::Read);
    assert!(read.text.contains("Your domain ends on 7 January"));
}

#[test]
fn a_file_that_cannot_be_read_says_why() {
    let mut torn = pdf("Torn");
    torn.truncate(torn.len() / 3);

    assert_eq!(state_of(&torn), DocumentState::Broken);
    assert_eq!(state_of(b"no document at all"), DocumentState::Broken);
    assert_eq!(state_of(b""), DocumentState::Broken);
    assert_eq!(state_of(&empty_pdf()), DocumentState::NoText);
    assert_eq!(
        state_of(include_bytes!("protected.pdf")),
        DocumentState::Protected
    );
}

/// `sh` stands for a helper that a file has brought to a halt.
#[cfg(target_os = "linux")]
fn halted(script: &str, limits: DocumentLimits) -> (DocumentState, Duration) {
    let arguments = vec!["-c".into(), script.into()];
    let reader = DocumentReader::with_limits("/bin/sh".into(), arguments, limits);
    let start = std::time::Instant::now();
    let read = reader.read(&pdf("Text")).expect("a helper");
    (read.state, start.elapsed())
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_that_never_ends_is_stopped() {
    let limits = DocumentLimits {
        time: Duration::from_millis(300),
        ..DocumentLimits::default()
    };
    let (state, took) = halted("exec sleep 30", limits);

    assert_eq!(state, DocumentState::TooHeavy);
    assert!(took < Duration::from_secs(5), "{took:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_that_takes_too_much_memory_is_stopped() {
    let limits = DocumentLimits {
        memory: 32 * 1024 * 1024,
        ..DocumentLimits::default()
    };
    let grows = "x=0123456789abcdef; while :; do x=$x$x; done";
    let (state, took) = halted(grows, limits);

    assert_eq!(state, DocumentState::TooHeavy);
    assert!(took < Duration::from_secs(10), "{took:?}");
}

#[test]
fn a_large_file_is_not_opened_and_a_long_text_is_cut() {
    let limits = DocumentLimits {
        file: 10,
        ..DocumentLimits::default()
    };
    let reader = DocumentReader::with_limits(helper(), Vec::new(), limits);
    let read = reader.read(&pdf("Text")).expect("a helper");
    assert_eq!(read.state, DocumentState::TooLarge);

    let limits = DocumentLimits {
        text: 20,
        ..DocumentLimits::default()
    };
    let reader = DocumentReader::with_limits(helper(), Vec::new(), limits);
    let read = reader
        .read(&pdf("A text that is far longer than that"))
        .expect("a helper");
    assert_eq!(read.state, DocumentState::Partly);
    assert!(read.text.len() <= 20);
}

#[test]
fn a_missing_helper_is_no_fault_of_the_file() {
    let reader = DocumentReader::new("/nowhere/reader".into(), Vec::new());
    assert!(reader.read(&pdf("Text")).is_err());
}
