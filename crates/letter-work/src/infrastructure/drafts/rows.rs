//! The text of a draft in its columns.

use chrono::{DateTime, Utc};
use letter_attention::{AccountId, MessageKey};
use letter_core::Address;
use letter_mail::{
    AttachedFile, Draft, DraftFile, DraftId, DraftSummary, HtmlBody, Original, OriginalText,
    ServerCopy, StoredDraft,
};
use rusqlite::{Connection, Row, named_params};

use super::super::columns::{Columns, Json, Time};
use crate::error::WorkError;

const PREVIEW_LENGTH: usize = 160;

/// What is written into `drafts`, without files.
pub(super) struct Fields<'a> {
    account: &'a str,
    draft: &'a Draft,
    original: OriginalColumns<'a>,
}

#[derive(Default)]
struct OriginalColumns<'a> {
    kind: Option<&'static str>,
    intro: Option<&'a str>,
    text: Option<&'a str>,
    html: Option<&'a str>,
    name: Option<&'a str>,
}

impl<'a> OriginalColumns<'a> {
    fn of(original: &'a Original) -> Self {
        let written = |kind, original: &'a OriginalText| Self {
            kind: Some(kind),
            intro: Some(&original.intro),
            text: Some(&original.text),
            html: original.html.as_ref().map(|html| html.markup.as_str()),
            name: None,
        };
        match original {
            Original::Quoted(original) => written("quoted", original),
            Original::Forwarded(original) => written("forwarded", original),
            Original::Attached(file) => Self {
                kind: Some("attached"),
                name: Some(&file.name),
                ..Self::default()
            },
        }
    }
}

impl<'a> Fields<'a> {
    pub fn of(account: &'a AccountId, draft: &'a Draft) -> Self {
        Self {
            account: account.as_str(),
            draft,
            original: draft
                .original
                .as_ref()
                .map(OriginalColumns::of)
                .unwrap_or_default(),
        }
    }

    pub fn insert(
        &self,
        work: &Connection,
        at: DateTime<Utc>,
        answers: Option<&MessageKey>,
    ) -> Result<DraftId, WorkError> {
        work.execute(
            "INSERT INTO drafts(account, changed_at, answers, to_whom, cc, bcc, subject, body,
                 reference_ids)
             VALUES('', ?1, ?2, '[]', '[]', '[]', '', '', '[]')",
            rusqlite::params![Time(at), answers.map(ToString::to_string)],
        )?;
        let id = DraftId(work.last_insert_rowid());
        self.write(work, id)?;
        Ok(id)
    }

    /// False when nothing changed. Another account has no copy yet.
    pub fn update(
        &self,
        work: &Connection,
        id: DraftId,
        at: DateTime<Utc>,
    ) -> Result<bool, WorkError> {
        let is_changed = self.write(work, id)?;
        if is_changed {
            work.execute(
                "UPDATE drafts SET changed_at = MAX(?2, changed_at + 1) WHERE id = ?1",
                rusqlite::params![id.0, Time(at)],
            )?;
        }
        Ok(is_changed)
    }

    fn write(&self, work: &Connection, id: DraftId) -> Result<bool, WorkError> {
        let Self {
            account,
            draft,
            original,
        } = self;
        let changed = work
            .prepare_cached(
                "UPDATE drafts SET
                     uploaded_at = CASE WHEN account = :account THEN uploaded_at END,
                     account = :account, sender = :sender, to_whom = :to, cc = :cc, bcc = :bcc,
                     subject = :subject, body = :body, html = :html, signature = :signature,
                     original_kind = :kind, original_intro = :intro, original_text = :text,
                     original_html = :design, original_name = :name,
                     in_reply_to = :parent, reference_ids = :references
                 WHERE id = :id AND (account, sender, to_whom, cc, bcc, subject, body, html,
                     signature, original_kind, original_intro, original_text, original_html,
                     original_name, in_reply_to, reference_ids)
                 IS NOT (:account, :sender, :to, :cc, :bcc, :subject, :body, :html, :signature,
                     :kind, :intro, :text, :design, :name, :parent, :references)",
            )?
            .execute(named_params! {
                ":id": id.0,
                ":account": account,
                ":sender": draft.from.as_ref().map(Json),
                ":to": Json(&draft.to),
                ":cc": Json(&draft.cc),
                ":bcc": Json(&draft.bcc),
                ":subject": draft.subject,
                ":body": draft.body,
                ":html": draft.html.as_ref().map(|html| &html.markup),
                ":signature": draft.signature,
                ":kind": original.kind,
                ":intro": original.intro,
                ":text": original.text,
                ":design": original.html,
                ":name": original.name,
                ":parent": draft.in_reply_to,
                ":references": Json(&draft.references),
            })?;
        Ok(changed > 0)
    }
}

/// A row of `drafts`.
pub(super) struct StoredRow {
    account: AccountId,
    content: Draft,
    answers: Option<MessageKey>,
    changed_at: DateTime<Utc>,
    uploaded_at: Option<DateTime<Utc>>,
    discarded_at: Option<DateTime<Utc>>,
}

impl StoredRow {
    pub fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        let people = |name: &str| row.get(name).map(|Json::<Vec<Address>>(people)| people);
        let sender: Option<Json<Address>> = row.get("sender")?;
        Ok(Self {
            account: account_of(row)?,
            content: Draft {
                from: sender.map(|Json(sender)| sender),
                to: people("to_whom")?,
                cc: people("cc")?,
                bcc: people("bcc")?,
                subject: row.get("subject")?,
                body: row.get("body")?,
                html: html_in(row, "html")?,
                signature: row.get("signature")?,
                original: original_from(row)?,
                in_reply_to: row.get("in_reply_to")?,
                references: row.get("reference_ids").map(|Json(ids)| ids)?,
                files: Vec::new(),
            },
            answers: answers_of(row)?,
            changed_at: row.time("changed_at")?,
            uploaded_at: row.optional_time("uploaded_at")?,
            discarded_at: row.optional_time("discarded_at")?,
        })
    }

    pub fn into_draft(
        mut self,
        id: DraftId,
        files: Vec<DraftFile>,
        copies: Vec<ServerCopy>,
    ) -> StoredDraft {
        self.content.put_files(files);
        StoredDraft {
            id,
            account: self.account,
            content: self.content,
            answers: self.answers,
            changed_at: self.changed_at,
            uploaded_at: self.uploaded_at,
            discarded_at: self.discarded_at,
            copies,
        }
    }
}

pub(super) fn summary_from(row: &Row<'_>) -> rusqlite::Result<DraftSummary> {
    let mut recipients = Vec::new();
    for name in ["to_whom", "cc", "bcc"] {
        let Json::<Vec<Address>>(people) = row.get(name)?;
        recipients.extend(people);
    }
    let beginning: String = row.get("beginning")?;
    let words: Vec<&str> = beginning.split_whitespace().collect();
    Ok(DraftSummary {
        id: DraftId(row.get("id")?),
        account: account_of(row)?,
        recipients,
        subject: row.get("subject")?,
        preview: words.join(" ").chars().take(PREVIEW_LENGTH).collect(),
        answers: answers_of(row)?,
        changed_at: row.time("changed_at")?,
        is_only_here: row.get("is_only_here")?,
        has_files: row.get("has_files")?,
    })
}

fn account_of(row: &Row<'_>) -> rusqlite::Result<AccountId> {
    let account: String = row.get("account")?;
    Ok(AccountId::from_address(&account))
}

/// A name that this program cannot read costs the link, not the draft.
fn answers_of(row: &Row<'_>) -> rusqlite::Result<Option<MessageKey>> {
    let answers: Option<String> = row.get("answers")?;
    Ok(answers.as_deref().and_then(MessageKey::parse))
}

fn html_in(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<HtmlBody>> {
    let markup: Option<String> = row.get(column)?;
    Ok(markup.map(|markup| HtmlBody {
        markup,
        images: Vec::new(),
    }))
}

fn original_from(row: &Row<'_>) -> rusqlite::Result<Option<Original>> {
    let kind: Option<String> = row.get("original_kind")?;
    let Some(kind) = kind else {
        return Ok(None);
    };
    if kind == "attached" {
        return Ok(Some(Original::Attached(AttachedFile {
            name: row.get("original_name")?,
            data: Vec::new(),
        })));
    }
    let original = OriginalText {
        intro: row.get("original_intro")?,
        text: row.get("original_text")?,
        html: html_in(row, "original_html")?,
    };
    Ok(Some(if kind == "forwarded" {
        Original::Forwarded(original)
    } else {
        Original::Quoted(original)
    }))
}
