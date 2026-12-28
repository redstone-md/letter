//! Conversations in the language of the interface, as the demo always had.

use letter_mail::FolderRole;

use super::world::{PERSONAL, Person, WORK};

pub(super) struct Sample {
    pub account: &'static str,
    pub role: FolderRole,
    /// Key of the subject and body under `demo` in the locale files.
    pub text: &'static str,
    /// `None` when the owner of the account wrote it.
    pub from: Option<Person>,
    pub to: &'static str,
    pub minutes_ago: i64,
    pub seen: bool,
    pub parent: Option<&'static str>,
    pub files: &'static [&'static str],
    pub is_newsletter: bool,
}

impl Sample {
    const fn received(
        account: &'static str,
        text: &'static str,
        from: Person,
        minutes_ago: i64,
        seen: bool,
    ) -> Self {
        Self {
            account,
            role: FolderRole::Inbox,
            text,
            from: Some(from),
            to: account,
            minutes_ago,
            seen,
            parent: None,
            files: &[],
            is_newsletter: false,
        }
    }

    const fn sent(
        account: &'static str,
        text: &'static str,
        to: &'static str,
        minutes_ago: i64,
        parent: &'static str,
    ) -> Self {
        Self {
            account,
            role: FolderRole::Sent,
            text,
            from: None,
            to,
            minutes_ago,
            seen: true,
            parent: Some(parent),
            files: &[],
            is_newsletter: false,
        }
    }

    const fn replying_to(mut self, parent: &'static str) -> Self {
        self.parent = Some(parent);
        self
    }

    const fn attached(mut self, files: &'static [&'static str]) -> Self {
        self.files = files;
        self
    }

    const fn designed(mut self) -> Self {
        self.is_newsletter = true;
        self
    }

    const fn filed(mut self, role: FolderRole) -> Self {
        self.role = role;
        self
    }
}

const TOMAS: Person = ("Tomas Lind", "tomas@northwind.example");
const AIGUL: Person = ("Aigul Serikova", "aigul@studio.example");
const PRINTER: Person = ("Harbour Print", "orders@harbourprint.example");
const LEO: Person = ("Leo Marsh", "leo.marsh@letterbox.example");
const LIBRARY: Person = ("City Library", "hold@library.example");
const LOTTERY: Person = ("Prize Office", "claim@prize-office.example");

pub(super) const SAMPLES: &[Sample] = &[
    Sample::received(WORK, "cover", AIGUL, 12, false).attached(&["cover-v3.pdf", "cover-v3.png"]),
    Sample::received(PERSONAL, "trip", LEO, 38, false),
    Sample::received(WORK, "review-3", TOMAS, 64, false).replying_to("review-2"),
    Sample::sent(WORK, "review-2", TOMAS.1, 95, "review-1"),
    Sample::received(WORK, "review-1", TOMAS, 140, true),
    Sample::received(PERSONAL, "news", LIBRARY, 60 * 7, false).designed(),
    Sample::received(PERSONAL, "library", LIBRARY, 60 * 26, true),
    Sample::received(WORK, "print", PRINTER, 60 * 29, true).attached(&["quote-1187.pdf"]),
    Sample::sent(PERSONAL, "tent-2", LEO.1, 60 * 49, "tent-1"),
    Sample::received(PERSONAL, "tent-1", LEO, 60 * 51, true),
    Sample::sent(WORK, "palette-2", AIGUL.1, 60 * 70, "palette-1"),
    Sample::received(WORK, "palette-1", AIGUL, 60 * 73, true),
    Sample::received(PERSONAL, "lottery", LOTTERY, 60 * 5, false).filed(FolderRole::Spam),
];
