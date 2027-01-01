//! Opening and saving the files of messages.

mod downloads;
mod files;
#[cfg(target_os = "linux")]
mod opener;
mod original;
mod place;

use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Context};
use letter_mail::{AttachedFile, MailError, Message, MessageId, MimeParser};
use rust_i18n::t;

pub use downloads::{Downloads, Part};
pub use files::is_program;
pub(super) use original::{original_name, source};

use super::{Session, notices::Offer};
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
        if self.mail.downloading.has(message.id, Part::Whole) {
            return;
        }
        self.with_source(message, Part::Whole, cx, |_| Ok(()), |_, (), _| {});
    }

    /// Opens a file with the program the system uses for it. Programs are
    /// saved instead, so that one click never runs what somebody sent.
    pub fn open_attachment(&mut self, message: &Message, index: usize, cx: &mut Context<Self>) {
        let Some(attachment) = message.attachments.get(index) else {
            return;
        };
        if self.mail.downloading.has(message.id, Part::File(index)) {
            return;
        }
        if is_program(&attachment.name) {
            return self.save_attachment(message, index, cx);
        }
        let folder = self.services.paths.opened_files_dir();
        let write = move |raw: Vec<u8>| {
            let file = attached_file(&raw, index)?;
            Ok(files::write_opened(&folder, &file.name, &file.data)?)
        };
        let file = Offer::SaveFile(message.id, index);
        self.with_source(
            message,
            Part::File(index),
            cx,
            write,
            |session, path, cx| {
                session.open_file(path, file, cx);
            },
        );
    }

    /// Without a program for it the file is offered for saving: nothing else
    /// would tell that the key did anything.
    #[cfg(target_os = "linux")]
    fn open_file(&mut self, path: PathBuf, instead: Offer, cx: &mut Context<Self>) {
        let opening = async move {
            let opening = tokio::task::spawn_blocking(move || opener::open(&path));
            anyhow::Ok(opening.await?)
        };
        self.run(opening, cx, |session, opened, cx| {
            if let Some(Err(error)) = opened {
                tracing::warn!(%error, "a file was not opened");
                session.inform(t!("notice.not_opened"), cx);
                session.offer(Some(instead));
            }
        });
    }

    /// The system asks for a program itself.
    #[cfg(not(target_os = "linux"))]
    #[allow(clippy::unused_self, reason = "the other system needs it")]
    fn open_file(&mut self, path: PathBuf, _: Offer, cx: &mut Context<Self>) {
        cx.open_with_system(&path);
    }

    /// Asks where to save a file of a mail.
    pub fn save_file_of(&mut self, id: MessageId, index: usize, cx: &mut Context<Self>) {
        self.with_message(id, cx, move |session, message, cx| {
            session.save_attachment(message, index, cx);
        });
    }

    /// Reads a mail that may not be on the screen, and goes on with it.
    pub fn with_message(
        &self,
        id: MessageId,
        cx: &mut Context<Self>,
        go_on: impl FnOnce(&mut Self, &Message, &mut Context<Self>) + 'static,
    ) {
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move { store.message(id) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |session, cx| match read {
                Ok(message) => go_on(session, &message, cx),
                Err(error) => {
                    session.report(error);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks where to save a file.
    pub fn save_attachment(&mut self, message: &Message, index: usize, cx: &mut Context<Self>) {
        let Some(attachment) = message.attachments.get(index) else {
            return;
        };
        if self.mail.downloading.has(message.id, Part::File(index)) {
            return;
        }
        let asking = Self::ask_for_file(&attachment.name, cx);
        let message = message.clone();
        cx.spawn(async move |this, cx| {
            let Some(place) = asking.await else {
                return;
            };
            let write = move |raw: Vec<u8>| {
                let file = attached_file(&raw, index)?;
                Ok(place.write(&file.name, &file.data)?)
            };
            this.update(cx, |session, cx| {
                let part = Part::File(index);
                session.with_source(&message, part, cx, write, |session, path, cx| {
                    session.report_saved(&path, cx);
                });
            })
            .ok();
        })
        .detach();
    }

    /// Saves every file of a message to one folder.
    pub fn save_all_attachments(&mut self, message: &Message, cx: &mut Context<Self>) {
        let asking = Self::ask_for_folder(cx);
        let message = message.clone();
        cx.spawn(async move |this, cx| {
            let Some(place) = asking.await else {
                return;
            };
            let write = move |raw: Vec<u8>| {
                for index in 0.. {
                    let Some(file) = MimeParser.attached_file(&raw, index) else {
                        break;
                    };
                    place.write(&file.name, &file.data)?;
                }
                Ok(place)
            };
            this.update(cx, |session, cx| {
                let part = Part::Whole;
                session.with_source(&message, part, cx, write, |session, place, cx| {
                    session.report_saved(place.path(), cx);
                });
            })
            .ok();
        })
        .detach();
    }

    fn report_saved(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.inform(t!("notice.saved", path = path.display()), cx);
    }

    /// Downloads a complete message, works on it off the interface thread and
    /// hands the result back.
    fn with_source<T: Send + 'static>(
        &mut self,
        message: &Message,
        part: Part,
        cx: &mut Context<Self>,
        work: impl FnOnce(Vec<u8>) -> anyhow::Result<T> + Send + 'static,
        finish: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let id: MessageId = message.id;
        let was_partial = message.state.is_partial();
        self.mail.downloading.begin(id, part);
        cx.notify();
        let gateway = self.services.gateway.clone();
        let task = async move {
            let raw = gateway.source(&account, id).await?;
            tokio::task::spawn_blocking(move || work(raw)).await?
        };
        self.run(task, cx, move |session, done, cx| {
            session.mail.downloading.end(id, part);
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

fn attached_file(raw: &[u8], index: usize) -> anyhow::Result<AttachedFile> {
    Ok(MimeParser
        .attached_file(raw, index)
        .ok_or(MailError::NotOnServer)?)
}
