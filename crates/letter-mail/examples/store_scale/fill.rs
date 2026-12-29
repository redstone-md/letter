use std::{error::Error, time::Instant};

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{
    Alternative, AlternativeKind, Arrival, ArrivalSource, Attachment, FactRecord, MessageContent,
    Place, SourceRange, TextPart,
};
use letter_mail::{
    Address, AnalysisRecord, FolderId, FolderRole, IncomingMessage, MailError, MailStore,
    MessageState, ReadStage,
};

use crate::words::Words;

/// Messages and unread messages of twelve accounts, in thousandths of all.
const ACCOUNTS: [(usize, usize); 12] = [
    (240, 74),
    (150, 16),
    (120, 10),
    (100, 8),
    (90, 7),
    (80, 6),
    (70, 5),
    (50, 3),
    (40, 2),
    (30, 2),
    (20, 1),
    (10, 1),
];
/// Shares of the folders in percent.
const FOLDERS: [(&str, FolderRole, usize); 8] = [
    ("INBOX", FolderRole::Inbox, 62),
    ("Sent", FolderRole::Sent, 8),
    ("Drafts", FolderRole::Drafts, 1),
    ("Archive", FolderRole::Archive, 17),
    ("Junk", FolderRole::Spam, 3),
    ("Trash", FolderRole::Trash, 4),
    ("Work", FolderRole::Other, 3),
    ("Lists", FolderRole::Other, 2),
];
const KINDS: [&str; 4] = ["person", "infrastructure", "newsletter", "money"];
const YEARS: f64 = 10.0;
/// Messages that the program handles at once.
const BATCH: usize = 25;
const SENDERS: usize = 20_000;

pub fn fill(store: &MailStore, messages: usize, with_text: bool) -> Result<(), Box<dyn Error>> {
    let mut words = Words::new();
    let start = Instant::now();
    let mut stored = 0;
    for (number, (size, unread)) in ACCOUNTS.into_iter().enumerate() {
        let address = format!("account{number}@example.org");
        let account = AccountId::from_address(&address);
        for (name, role, share) in FOLDERS {
            let folder = store.save_folder(&account, name, name, role)?;
            let count = messages * size * share / 100_000;
            let unread = if role == FolderRole::Inbox {
                messages * unread / 1000
            } else {
                0
            };
            let mut parent = None;
            let mut batch = Vec::with_capacity(BATCH);
            for index in 0..count {
                let age = (count - index) as f64 / count as f64 * YEARS * 365.0 * 86_400.0;
                let mut message = message(&mut words, &address, role, age as i64, &mut parent);
                if !with_text {
                    message.body.clear();
                    message.content.alternatives.clear();
                }
                let state = MessageState {
                    uid: Some(index as u32 + 1),
                    seen: words.below(count.max(1)) >= unread,
                    stage: if with_text {
                        ReadStage::Complete
                    } else {
                        ReadStage::Headers
                    },
                    ..MessageState::default()
                };
                batch.push((message, state));
                if batch.len() == BATCH || index + 1 == count {
                    stored += keep(store, &account, folder, &batch, &mut words)?;
                    batch.clear();
                }
            }
            println!("{stored} messages after {:.0?}", start.elapsed());
        }
    }
    Ok(())
}

/// The way of the synchronisation: messages first, and then what the analysis
/// says about them.
fn keep(
    store: &MailStore,
    account: &AccountId,
    folder: FolderId,
    batch: &[(IncomingMessage, MessageState)],
    words: &mut Words,
) -> Result<usize, MailError> {
    let ids = store.insert_messages(account, folder, batch)?;
    let records: Vec<_> = ids
        .into_iter()
        .flatten()
        .map(|id| (id, analysis(words)))
        .collect();
    let analyses: Vec<_> = records
        .iter()
        .map(|(id, record)| (*id, record, ReadStage::Complete))
        .collect();
    store.save_analyses(&analyses)?;
    Ok(records.len())
}

/// Three of ten messages answer the one before them.
fn message(
    words: &mut Words,
    owner: &str,
    role: FolderRole,
    age: i64,
    parent: &mut Option<String>,
) -> IncomingMessage {
    let sender = words.often_small(SENDERS);
    let person = Address::new(
        format!("{} {}", words.word(sender), words.word(sender * 7)),
        format!("s{sender}@host{}.example", sender % 4000),
    );
    let me = Address::new("Me", owner);
    let (from, to) = match role {
        FolderRole::Sent | FolderRole::Drafts => (me, person),
        _ => (person, me),
    };
    let rfc_id = format!("{:016x}.mail@host.example", (words.share() * 1e18) as u64);
    let answers = words.below(10) < 3;
    let references: Vec<String> = parent.take().filter(|_| answers).into_iter().collect();
    *parent = Some(rfc_id.clone());

    // From 15 to 1,500 words, about 185 in the middle.
    let length = 15.0 * 100_f64.powf((words.share() + words.share()) / 2.0);
    let body = words.text(length as usize);
    let mut alternatives = vec![Alternative::whole(AlternativeKind::Plain, body.clone())];
    if words.below(2) == 0 {
        let designed = format!("{body}\nUnsubscribe");
        alternatives.push(Alternative::whole(AlternativeKind::Html, designed));
    }
    // Every tenth message brings a file.
    let attachments = if words.below(10) == 0 {
        vec![Attachment {
            name: format!("{}_{}.pdf", words.text(1), words.below(5000)),
            size: 40_000,
            media_type: "application/pdf".into(),
        }]
    } else {
        Vec::new()
    };
    let sent_at = Utc::now() - TimeDelta::seconds(age);
    let subject_length = 3 + words.below(7);
    IncomingMessage {
        sent_at,
        arrival: Arrival {
            at: Some(sent_at),
            source: ArrivalSource::Received,
            is_uncertain: false,
        },
        html: None,
        content: MessageContent {
            message_id: Some(rfc_id.clone()),
            in_reply_to: references.first().cloned(),
            references,
            from: vec![from],
            to: vec![to],
            subject: words.text(subject_length),
            attachments,
            written_at: Some(sent_at),
            alternatives,
            ..MessageContent::default()
        },
        rfc_id,
        body,
    }
}

fn analysis(words: &mut Words) -> AnalysisRecord {
    let place = match words.below(100) {
        0 => Place::NeedsMe,
        1..=9 => Place::Unclear,
        10 => Place::Later,
        11..=54 => Place::Ordinary,
        55..=96 => Place::Quiet,
        _ => Place::Spam,
    };
    let plain = |kind: &str, value: &str| FactRecord {
        kind: kind.into(),
        value: value.into(),
        source: None,
    };
    let fact = |kind: &str, value: &str| FactRecord {
        source: Some(SourceRange {
            part: TextPart::Plain,
            start: 0,
            end: 9,
        }),
        ..plain(kind, value)
    };
    AnalysisRecord {
        place,
        rule_version: 1,
        records: vec![
            plain(FactRecord::TYPE, KINDS[words.below(KINDS.len())]),
            plain(FactRecord::MARK, "amount"),
            fact("sender", r#"{"standing":"proven","relation":"known"}"#),
            fact("reason", r#"{"rule":"R5","value":3}"#),
            fact("facts", &facts(words)),
        ],
    }
}

/// About as long as what the rules write: mostly the prints of the sentences.
fn facts(words: &mut Words) -> String {
    let count = 5 + words.below(30);
    let prints: Vec<String> = (0..count)
        .map(|_| ((words.share() * u64::MAX as f64) as u64).to_string())
        .collect();
    let names: Vec<String> = [
        "party",
        "standing",
        "relation",
        "findings",
        "language",
        "objects",
        "links",
        "dates",
        "pictures",
        "subject_mask",
        "link_domains",
        "file_types",
        "is_complete",
        "part",
    ]
    .iter()
    .map(|name| format!("\"{name}\":{{\"value\":null,\"is_certain\":false}}"))
    .collect();
    format!(
        "{{{},\"sentences\":[{}]}}",
        names.join(","),
        prints.join(",")
    )
}
