//! The process that reads one file. It knows nothing but the bytes on its
//! standard input, and writes the text to its standard output.

use std::{
    io::{self, Read, Write},
    panic::{AssertUnwindSafe, catch_unwind, set_hook},
    process::ExitCode,
    thread,
    time::Duration,
};

use pdf_extract::{Document, PlainTextOutput, output_doc_page};

use super::Verdict;

/// Ends the process when nobody is left who would stop it.
const LONGEST_LIFE: Duration = Duration::from_secs(60);
const MOST_PAGES: usize = 300;

/// The whole work of the helper process: reads a PDF file from the standard
/// input and writes its text to the standard output. `DocumentReader` starts
/// it; a program calls this first when it was started as its own helper.
pub fn read_document() -> ExitCode {
    // The caller learns everything from the exit code.
    set_hook(Box::new(|_| {}));
    thread::spawn(|| {
        thread::sleep(LONGEST_LIFE);
        std::process::abort();
    });
    let mut file = Vec::new();
    let verdict = match io::stdin().lock().read_to_end(&mut file) {
        Ok(_) => catch_unwind(|| read(&file)).unwrap_or(Verdict::Broken),
        Err(_) => Verdict::Broken,
    };
    ExitCode::from(verdict as u8)
}

fn read(file: &[u8]) -> Verdict {
    let Ok(mut document) = Document::load_mem(file) else {
        return Verdict::Broken;
    };
    if document.is_encrypted() && document.decrypt("").is_err() {
        return Verdict::Protected;
    }
    let pages: Vec<u32> = document.get_pages().into_keys().collect();
    let mut failed = pages.len().saturating_sub(MOST_PAGES);
    let mut written = 0;
    for page in pages.iter().take(MOST_PAGES) {
        // The library gives up a page by a panic; the others may be sound.
        let text = catch_unwind(AssertUnwindSafe(|| text_of(&document, *page)));
        match text {
            Ok(Some(text)) => {
                let mut output = io::stdout().lock();
                if output.write_all(text.as_bytes()).is_err() || output.flush().is_err() {
                    return Verdict::Partly;
                }
                written += 1;
            }
            Ok(None) | Err(_) => failed += 1,
        }
    }
    match (failed, written) {
        (0, 1..) => Verdict::Whole,
        (_, 1..) => Verdict::Partly,
        _ => Verdict::Broken,
    }
}

fn text_of(document: &Document, page: u32) -> Option<String> {
    let mut text = String::new();
    let mut output = PlainTextOutput::new(&mut text);
    output_doc_page(document, &mut output, page).ok()?;
    text.push('\n');
    Some(text)
}
