//! Passing a mail on, inside a new letter or as the file it is.

use std::sync::Arc;

use chrono::Utc;
use gpui::Context;
use letter_accounts::Account;
use letter_core::MessageContent;
use letter_mail::{
    Address, AttachedFile, Draft, DraftFile, DraftFileRole, Message, MimeParser, Original,
    OriginalText, ReadStage,
};
use rust_i18n::t;
use tokio::task::spawn_blocking;

use super::{
    LetterFile,
    answering::{Quote, with_loaded_pictures},
};
use crate::{
    app::services::Services,
    session::{
        Session,
        attachments::{original_name, source},
    },
    shared::dates::DateLabel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardAs {
    /// Its words, design and files.
    Text,
    /// With every header, for those who look into abuse.
    File,
}

impl Session {
    /// Opens a letter with a mail inside. The case of that mail stays as it is.
    /// With `with_pictures` the pictures travel that the user has loaded.
    pub fn forward(
        &mut self,
        message: &Message,
        way: ForwardAs,
        with_pictures: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        // A letter in the composer stays there until it is closed.
        let writing = &mut self.writing;
        if writing.in_composer.is_some() || writing.forwarding.is_some() {
            return;
        }
        writing.forwarding = Some(message.id);
        self.inform(t!("compose.reading_original"), cx);
        let (services, message) = (self.services.clone(), message.clone());
        let owner = account.id.clone();
        let work = async move {
            // The mail may have been cut when it was stored.
            let raw = source(&services, &account, message.clone()).await;
            if let Err(error) = &raw {
                tracing::warn!(%error, "a forwarded mail is not complete");
            }
            let pictures = services.pictures.clone();
            let build = move || build(&services, &account, &message, way, raw.ok());
            let (mut draft, files) = spawn_blocking(build).await??;
            let mut quote = draft.original.take().map(Quote::new);
            if with_pictures && let Some(plain) = quote.take() {
                quote = Some(with_loaded_pictures(plain, &pictures).await);
            }
            Ok((draft, quote, files))
        };
        self.run(work, cx, move |session, built, cx| {
            let Some((mut draft, quote, files)) = built else {
                session.writing.forwarding = None;
                return;
            };
            let mut all = files;
            if let Some(quote) = quote {
                draft.original = Some(quote.original);
                all.extend(quote.pictures.iter().filter_map(LetterFile::kept));
            }
            session.write_down(
                move |dispatch| {
                    let (now, drafts) = (Utc::now(), &dispatch.drafts);
                    let id = drafts.create(now, &owner, None, &draft)?;
                    drafts.save_files(id, now, &all)?;
                    Ok(id)
                },
                cx,
                |session, id, cx| match id {
                    Some(id) => session.open_draft(id, cx),
                    None => session.writing.forwarding = None,
                },
            );
        });
    }
}

/// The letter with the mail inside, and the files of that mail. What could not
/// be read has no content: it is named as missing and holds the letter back.
fn build(
    services: &Services,
    account: &Account,
    message: &Message,
    way: ForwardAs,
    raw: Option<Vec<u8>>,
) -> anyhow::Result<(Draft, Vec<DraftFile>)> {
    if way == ForwardAs::File {
        let content = services.store.content(message.id)?;
        let original = Original::Attached(AttachedFile {
            name: original_name(&message.subject, "eml"),
            data: raw.unwrap_or_default(),
        });
        let draft = Draft::forward(message, &content, account, original);
        return Ok((draft, Vec::new()));
    }
    let raw = raw.as_deref();
    let whole = raw.and_then(|raw| MimeParser.parse(raw, None, ReadStage::Complete));
    let (content, text, html) = match whole {
        Some(whole) => (whole.content, whole.body, whole.html),
        None => (
            services.store.content(message.id)?,
            message.body.clone(),
            services.store.html(message.id)?,
        ),
    };
    let named = content.attachments.iter().enumerate();
    let files = named
        .filter(|(_, file)| !file.is_signature())
        .map(|(index, file)| {
            let read = raw.and_then(|raw| MimeParser.attached_file(raw, index));
            DraftFile {
                role: DraftFileRole::Attached,
                name: file.name.clone(),
                data: read.map(|file| file.data).unwrap_or_default(),
            }
        });
    let files = files.collect();
    let original = Original::Forwarded(OriginalText {
        intro: head(&content),
        text,
        html: html.filter(|html| !html.markup.trim().is_empty()),
    });
    Ok((Draft::forward(message, &content, account, original), files))
}

/// From, to, date and subject, as the user would write them above a copy.
fn head(content: &MessageContent) -> String {
    let names = |people: &[Address]| {
        let people: Vec<_> = people.iter().map(Address::typed).collect();
        people.join(", ")
    };
    let date = content.written_at.map(|at| DateLabel::new(at).in_full());
    let lines = [
        (t!("compose.head.from"), names(&content.from)),
        (t!("compose.head.to"), names(&content.to)),
        (t!("compose.head.cc"), names(&content.cc)),
        (t!("compose.head.date"), date.unwrap_or_default()),
        (t!("compose.head.subject"), content.subject.clone()),
    ];
    let lines = lines.into_iter().filter(|(_, words)| !words.is_empty());
    let lines: Vec<_> = lines
        .map(|(name, words)| format!("{name}: {words}"))
        .collect();
    format!("{}\n{}", t!("compose.head.title"), lines.join("\n"))
}

impl LetterFile {
    /// The content of a file that was read already.
    fn kept(&self) -> Option<DraftFile> {
        match self {
            Self::Kept(file) => Some(Arc::unwrap_or_clone(file.clone())),
            Self::OnDisk(_) => None,
        }
    }
}
