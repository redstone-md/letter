//! The folder that gets a copy of everything once a day.

use std::path::PathBuf;

use gpui::{AppContext as _, Context, PathPromptOptions};
use rust_i18n::t;

use super::DataState;
use crate::session::Session;

impl Session {
    pub fn choose_copy_folder(&mut self, cx: &mut Context<Self>) {
        if !self.has_own_data() {
            return;
        }
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = answer.await else { return };
            this.update(cx, |session, cx| match answer {
                Ok(folders) => {
                    let folder = folders.and_then(|folders| folders.into_iter().next());
                    if let Some(folder) = folder {
                        session.copy_into(Some(folder), cx);
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "no file dialog");
                    session.tell(t!("data.no_dialog_folder"), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The first copy is made at once, so that a folder that cannot be written
    /// is known now and not in three days. Copies that are there stay.
    pub fn copy_into(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let has_folder = folder.is_some();
        self.change_settings(cx, |settings| settings.data.copy_folder = folder);
        let state = self.area_mut::<DataState>();
        (state.is_copying, state.copying) = (has_folder, None);
        self.look_after(cx);
        if !has_folder {
            return;
        }
        let backup = self.services.backup.clone();
        let writing = cx.background_spawn(async move { backup.copy_to_folder() });
        cx.spawn(async move |this, cx| {
            let copied = writing.await.map(|_| ()).map_err(Into::into);
            this.update(cx, |session, cx| {
                let state = session.area_mut::<DataState>();
                (state.is_copying, state.copying) = (false, Some(copied));
                session.look_after(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
