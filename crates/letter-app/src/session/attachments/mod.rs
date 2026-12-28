//! Opening and saving the files of messages.

mod files;
mod original;

use std::path::{Path, PathBuf};

use gpui::Context;
use letter_core::AppPaths;
use letter_mail::{AttachedFile, MailError, Message, MessageId, MimeParser};
use rust_i18n::t;

pub use files::is_program;

use super::Session;
use crate::app::triage::Errand;

impl Session {
    /// Removes files opened long ago.
    pub(super) fn tidy_opened_files(&self) {
        let folder = self.services.paths.opened_files_dir();
        self.services
            .runtime
            .spawn_blocking(move || files::remove_old_opened(&folder));
    }

    /// Fetches the rest of the selected message if only its beginning is here.
    pub(super) fn complete_selected(&mut self, cx: &mut Context<Self>) {
        let partial = self
            .selected_message()
            .filter(|message| {
                message.state.is_partial() && !self.mail.completed.contains(&message.id)
            })
            .cloned();
        if let Some(message) = partial {
            // One attempt: a failure would otherwise repeat with every reload.
            self.mail.completed.insert(message.id);
            self.complete(&message, cx);
        }
    }

    /// Fetches the rest of a message known only in part.
    pub fn complete(&mut self, message: &Message, cx: &mut Context<Self>) {
        self.with_source(message, cx, |_| Ok(()), |_, (), _| {});
    }

    /// Opens a file with the program the system uses for it. Programs are
    /// saved instead, so that one click never runs what somebody sent.
    pub fn open_attachment(&mut self, message: &Message, index: usize, cx: &mut Context<Self>) {
        let Some(attachment) = message.attachments.get(index) else {
            return;
        };
        if is_program(&attachment.name) {
            return self.save_attachment(message, index, cx);
        }
        let folder = self.services.paths.opened_files_dir();
        let write = move |raw: Vec<u8>| {
            let file = attached_file(&raw, index)?;
            Ok(files::write_opened(&folder, &file.name, &file.data)?)
        };
        self.with_source(message, cx, write, |_, path, cx| cx.open_with_system(&path));
    }

    /// Asks where to save a file.
    pub fn save_attachment(&mut self, message: &Message, index: usize, cx: &mut Context<Self>) {
        let Some(attachment) = message.attachments.get(index) else {
            return;
        };
        let downloads = AppPaths::downloads_dir();
        let answer = cx.prompt_for_new_path(&downloads, Some(&attachment.name));
        let message = message.clone();
        cx.spawn(async move |this, cx| {
            let chosen = match answer.await {
                Ok(Ok(Some(path))) => Some(path),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "no file dialog, saving to downloads");
                    None
                }
            };
            let write = move |raw: Vec<u8>| {
                let file = attached_file(&raw, index)?;
                Ok(match chosen {
                    Some(path) => {
                        files::write_chosen(&path, &file.data)?;
                        path
                    }
                    None => files::write_new(&downloads, &file.name, &file.data)?,
                })
            };
            this.update(cx, |session, cx| {
                session.with_source(&message, cx, write, |session, path, cx| {
                    session.report_saved(&path, cx);
                });
            })
            .ok();
        })
        .detach();
    }

    /// Saves every file of a message to the downloads folder.
    pub fn save_all_attachments(&mut self, message: &Message, cx: &mut Context<Self>) {
        let write = |raw: Vec<u8>| {
            let folder = AppPaths::downloads_dir();
            for index in 0.. {
                let Some(file) = MimeParser.attached_file(&raw, index) else {
                    break;
                };
                files::write_new(&folder, &file.name, &file.data)?;
            }
            Ok(folder)
        };
        self.with_source(message, cx, write, |session, folder, cx| {
            session.report_saved(&folder, cx);
        });
    }

    fn report_saved(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.inform(t!("notice.saved", path = path.display()), cx);
    }

    /// Downloads a complete message, works on it off the interface thread and
    /// hands the result back.
    fn with_source<T: Send + 'static>(
        &mut self,
        message: &Message,
        cx: &mut Context<Self>,
        work: impl FnOnce(Vec<u8>) -> anyhow::Result<T> + Send + 'static,
        finish: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let id: MessageId = message.id;
        let was_partial = message.state.is_partial();
        *self.mail.downloading.entry(id).or_default() += 1;
        cx.notify();
        let gateway = self.services.gateway.clone();
        let task = async move {
            let raw = gateway.source(&account, id).await?;
            tokio::task::spawn_blocking(move || work(raw)).await?
        };
        self.run(task, cx, move |session, done, cx| {
            if let Some(count) = session.mail.downloading.get_mut(&id) {
                *count -= 1;
                if *count == 0 {
                    session.mail.downloading.remove(&id);
                }
            }
            if was_partial {
                // The whole text may ask for more than its beginning did.
                session.send_for(Errand::CatchUp);
                session.reload(cx);
            }
            if let Some(done) = done {
                finish(session, done, cx);
            }
        });
    }
}

/// Reads files chosen for sending.
pub(super) fn read_files(paths: &[PathBuf]) -> anyhow::Result<Vec<AttachedFile>> {
    paths
        .iter()
        .map(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let data = std::fs::read(path).map_err(|error| {
                anyhow::anyhow!(t!("error.file", name = name, reason = error).into_owned())
            })?;
            Ok(AttachedFile {
                name: name.into_owned(),
                data,
            })
        })
        .collect()
}

fn attached_file(raw: &[u8], index: usize) -> anyhow::Result<AttachedFile> {
    Ok(MimeParser
        .attached_file(raw, index)
        .ok_or(MailError::NotOnServer)?)
}
