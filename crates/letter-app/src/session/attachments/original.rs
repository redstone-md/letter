//! The message as it came, byte by byte: for mail that Letter cannot show, and
//! for mail that the server gave away.

use std::path::PathBuf;

use gpui::Context;
use letter_accounts::Account;
use letter_attention::KeptCopies;
use letter_mail::{Message, MessageId, Received};
use rust_i18n::t;

use super::{Part, Session, files};
use crate::app::services::Services;

/// In bytes. Longer names are cut; most systems take 255 and no more.
const LONGEST_NAME: usize = 160;

impl Session {
    /// Asks where to save the source of a message.
    pub fn save_original(&mut self, message: &Message, cx: &mut Context<Self>) {
        let name = original_name(&message.subject, "eml");
        let asking = Self::ask_for_file(&name, cx);
        let message = message.clone();
        cx.spawn(async move |this, cx| {
            let Some(place) = asking.await else {
                return;
            };
            let write = move |raw: Vec<u8>| Ok(place.write(&name, &raw)?);
            this.update(cx, |session, cx| {
                session.write_original(&message, write, cx, |session, path, cx| {
                    session.report_saved(&path, cx);
                });
            })
            .ok();
        })
        .detach();
    }

    /// Saves the mail that keys act on.
    pub fn save_current(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.current_message() else {
            return;
        };
        let store = self.services.store.clone();
        let reading =
            async move { Ok(tokio::task::spawn_blocking(move || store.message(id)).await??) };
        self.run(reading, cx, |session, message, cx| {
            if let Some(message) = message {
                session.save_original(&message, cx);
            }
        });
    }

    /// Opens the source in the program for plain text. Under the name of a mail
    /// it would open in a mail program.
    pub fn show_original(&mut self, message: &Message, cx: &mut Context<Self>) {
        let name = original_name(&message.subject, "txt");
        let folder = self.services.paths.opened_files_dir();
        let write = move |raw: Vec<u8>| Ok(files::write_opened(&folder, &name, &raw)?);
        self.write_original(message, write, cx, |_, path, cx| cx.open_with_system(&path));
    }

    fn write_original(
        &mut self,
        message: &Message,
        write: impl FnOnce(Vec<u8>) -> anyhow::Result<PathBuf> + Send + 'static,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let work = self.original(message, cx, |raw| async move {
            tokio::task::spawn_blocking(move || write(raw)).await?
        });
        let id = message.id;
        if let Some(work) = work {
            self.run(work, cx, move |session, path, cx| {
                session.end_download(id, Part::Original);
                if let Some(path) = path {
                    finish(session, path, cx);
                }
            });
        }
    }

    /// Puts a message that the server lost back into its inbox.
    pub fn restore_to_inbox(&mut self, message: &Message, cx: &mut Context<Self>) {
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let id = message.id;
        if !self.mail.restored.insert(id) {
            return;
        }
        let Some(work) = self.original(message, cx, |raw| async move { Ok(raw) }) else {
            return;
        };
        self.mail.restoring.insert(id);
        self.run(work, cx, move |session, raw, cx| {
            session.end_download(id, Part::Original);
            match raw {
                Some(raw) => session.put_into_inbox(id, account, raw, cx),
                None => session.end_restoring(id, false),
            }
        });
    }

    fn put_into_inbox(
        &mut self,
        id: MessageId,
        account: Account,
        raw: Vec<u8>,
        cx: &mut Context<Self>,
    ) {
        let gateway = self.services.gateway.clone();
        let work = async move { Ok(gateway.restore_to_inbox(&account, &raw).await?) };
        self.run(work, cx, move |session, done, cx| {
            session.end_restoring(id, done.is_some());
            if done.is_some() {
                session.inform(t!("moved.inbox"), cx);
                session.synchronize(cx);
            }
        });
    }

    fn end_restoring(&mut self, id: MessageId, is_done: bool) {
        self.mail.restoring.remove(&id);
        if !is_done {
            self.mail.restored.remove(&id);
        }
    }

    /// Does something with the source: the copy that was kept, or what the
    /// server has. Whoever runs it says when the download is over.
    fn original<A, T, F>(
        &mut self,
        message: &Message,
        cx: &mut Context<Self>,
        act: A,
    ) -> Option<impl Future<Output = anyhow::Result<T>> + Send + use<A, T, F>>
    where
        A: FnOnce(Vec<u8>) -> F + Send + 'static,
        T: Send + 'static,
        F: Future<Output = anyhow::Result<T>> + Send,
    {
        let account = self.account(&message.account).cloned()?;
        let received = self.begin_download(message.id, Part::Original, cx);
        let (services, message) = (self.services.clone(), message.clone());
        Some(async move { act(source(&services, &account, message, &received).await?).await })
    }
}

pub(in crate::session) async fn source(
    services: &Services,
    account: &Account,
    message: Message,
    received: &Received,
) -> anyhow::Result<Vec<u8>> {
    let (work, key) = (services.work.clone(), message.key);
    let kept = tokio::task::spawn_blocking(move || work.copy(&key)).await??;
    match kept.filter(|copy| copy.is_complete) {
        Some(copy) => Ok(copy.source),
        None => {
            let source = services.gateway.source(account, message.id, received);
            Ok(source.await?)
        }
    }
}

/// The subject as the name of a file.
pub(in crate::session) fn original_name(subject: &str, kind: &str) -> String {
    let mut name: String = subject
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .collect();
    name.truncate(name.floor_char_boundary(LONGEST_NAME));
    name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(|letter: char| letter == '.' || letter.is_whitespace());
    let name = if name.is_empty() { "message" } else { name };
    format!("{name}.{kind}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_cannot_leave_the_folder() {
        assert_eq!(original_name("../../etc/passwd", "eml"), "etc passwd.eml");
        assert_eq!(original_name("C:\\a?\n", "eml"), "C a.eml");
        assert_eq!(original_name(" .. ", "eml"), "message.eml");
        assert!(original_name(&"🎄".repeat(90), "eml").len() < 200);
    }
}
