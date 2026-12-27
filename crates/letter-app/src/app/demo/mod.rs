mod newsletter;

use chrono::{TimeDelta, Utc};
use letter_accounts::{Account, AccountId};
use letter_mail::{
    Address, Attachment, FolderRole, IncomingMessage, MailError, MailStore, MessageState,
};
use rust_i18n::t;

pub use newsletter::Pictures;

const WORK: &str = "mira@northwind.example";
const PERSONAL: &str = "mira.sol@letterbox.example";

struct Sample {
    account: &'static str,
    role: FolderRole,
    /// Key of the subject and body under `demo` in the locale files.
    text: &'static str,
    /// `None` when the owner of the account wrote it.
    from: Option<(&'static str, &'static str)>,
    to: &'static str,
    minutes_ago: i64,
    seen: bool,
    parent: Option<&'static str>,
    attachment: Option<(&'static str, u64)>,
    is_newsletter: bool,
}

impl Sample {
    const fn received(
        account: &'static str,
        text: &'static str,
        from: (&'static str, &'static str),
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
            attachment: None,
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
            attachment: None,
            is_newsletter: false,
        }
    }

    const fn replying_to(mut self, parent: &'static str) -> Self {
        self.parent = Some(parent);
        self
    }

    const fn attached(mut self, name: &'static str, size: u64) -> Self {
        self.attachment = Some((name, size));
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

const TOMAS: (&str, &str) = ("Tomas Lind", "tomas@northwind.example");
const AIGUL: (&str, &str) = ("Aigul Serikova", "aigul@studio.example");
const PRINTER: (&str, &str) = ("Harbour Print", "orders@harbourprint.example");
const LEO: (&str, &str) = ("Leo Marsh", "leo.marsh@letterbox.example");
const LIBRARY: (&str, &str) = ("City Library", "hold@library.example");
const LOTTERY: (&str, &str) = ("Prize Office", "claim@prize-office.example");

const SAMPLES: &[Sample] = &[
    Sample::received(WORK, "cover", AIGUL, 12, false).attached("cover-v3.pdf", 2_418_000),
    Sample::received(PERSONAL, "trip", LEO, 38, false),
    Sample::received(WORK, "review-3", TOMAS, 64, false).replying_to("review-2"),
    Sample::sent(WORK, "review-2", TOMAS.1, 95, "review-1"),
    Sample::received(WORK, "review-1", TOMAS, 140, true),
    Sample::received(PERSONAL, "news", LIBRARY, 60 * 7, false).designed(),
    Sample::received(PERSONAL, "library", LIBRARY, 60 * 26, true),
    Sample::received(WORK, "print", PRINTER, 60 * 29, true).attached("quote-1187.pdf", 184_000),
    Sample::sent(PERSONAL, "tent-2", LEO.1, 60 * 49, "tent-1"),
    Sample::received(PERSONAL, "tent-1", LEO, 60 * 51, true),
    Sample::sent(WORK, "palette-2", AIGUL.1, 60 * 70, "palette-1"),
    Sample::received(WORK, "palette-1", AIGUL, 60 * 73, true),
    Sample::received(PERSONAL, "lottery", LOTTERY, 60 * 5, false).filed(FolderRole::Spam),
];

pub fn accounts() -> Vec<Account> {
    [WORK, PERSONAL]
        .iter()
        .filter_map(|address| Account::from_address("Mira Sol", address).ok())
        .collect()
}

/// Fills an empty store with a few conversations in the active language.
pub fn fill(store: &MailStore) -> Result<(), MailError> {
    for address in [WORK, PERSONAL] {
        let account = AccountId::from_address(address);
        for role in FolderRole::STANDARD {
            store.save_folder(&account, role.as_str(), role.as_str(), role)?;
        }
    }
    // Oldest first, so replies find the thread they belong to.
    for (index, sample) in SAMPLES.iter().rev().enumerate() {
        let account = AccountId::from_address(sample.account);
        let folder = store.folder_with_role(&account, sample.role)?;
        let (name, email) = sample.from.unwrap_or(("Mira Sol", sample.account));
        let subject = t!(format!("demo.{}.subject", sample.text)).into_owned();
        let body = t!(format!("demo.{}.body", sample.text)).into_owned();
        let message = IncomingMessage {
            rfc_id: format!("{}@demo", sample.text),
            in_reply_to: sample.parent.map(|parent| format!("{parent}@demo")),
            references: Vec::new(),
            from: Address::new(name, email),
            recipients: vec![Address::new("", sample.to)],
            html: sample
                .is_newsletter
                .then(|| newsletter::design(&subject, &body)),
            subject,
            sent_at: Utc::now() - TimeDelta::minutes(sample.minutes_ago),
            body,
            attachments: sample
                .attachment
                .map(|(name, size)| Attachment {
                    name: name.into(),
                    size,
                })
                .into_iter()
                .collect(),
            is_mailing_list: sample.is_newsletter,
            flagged_as_spam: false,
        };
        let state = MessageState {
            uid: Some(index as u32 + 1),
            seen: sample.seen,
            ..MessageState::default()
        };
        store.insert_message(&account, folder.id, &message, state)?;
    }
    Ok(())
}
