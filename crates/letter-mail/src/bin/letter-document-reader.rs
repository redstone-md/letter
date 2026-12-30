//! The helper process that reads one PDF file.

use std::process::ExitCode;

fn main() -> ExitCode {
    letter_mail::read_document()
}
