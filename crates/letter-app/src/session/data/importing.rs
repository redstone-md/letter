//! Reads a file, shows what it would change, and adds it after a yes.

use std::{path::PathBuf, sync::Arc};

use chrono::Utc;
use gpui::{AppContext as _, Context, PathPromptOptions};
use letter_accounts::Account;
use letter_work::{Import, ImportChoices, ImportPreview};
use rust_i18n::t;

use super::{Asking, DataFault, DataState};
use crate::session::{Page, Session};

pub struct Importing {
    /// The name of the file.
    pub file: String,
    pub choices: ImportChoices,
    pub stage: ImportStage,
}

pub enum ImportStage {
    Reading,
    /// Nothing has changed yet.
    Asking(Arc<Import>, Arc<ImportPreview>),
    Applying,
    /// These accounts need a sign-in.
    Done(Vec<Account>),
    Failed(DataFault),
}

impl Session {
    pub fn choose_import(&mut self, cx: &mut Context<Self>) {
        if !self.has_own_data() {
            return;
        }
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = answer.await else { return };
            this.update(cx, |session, cx| match answer {
                Ok(files) => {
                    if let Some(file) = files.and_then(|files| files.into_iter().next()) {
                        session.look_into(file, cx);
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "no file dialog");
                    session.tell(t!("data.no_dialog_file"), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Reads a file and says what it would add. Nothing changes.
    pub(crate) fn look_into(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        let (services, settings) = (self.services.clone(), self.settings.clone());
        let name = file.file_name().unwrap_or(file.as_os_str());
        let name = name.to_string_lossy().into_owned();
        let reading = cx.background_spawn(async move {
            let transfer = services.backup.transfer();
            let import = transfer.open(&file, Utc::now())?;
            let preview = import.preview(&transfer, &settings)?;
            Ok::<_, DataFault>((Arc::new(import), Arc::new(preview)))
        });
        // On a new computer nobody has set anything that would be lost.
        let is_new = self.accounts.is_empty();
        let state = self.area_mut::<DataState>();
        state.asking = Some(Asking::Import(Importing {
            file: name,
            choices: ImportChoices {
                settings: is_new,
                access: false,
            },
            stage: ImportStage::Reading,
        }));
        state.is_open = true;
        state.reading = Some(cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |session, cx| {
                let stage = match read {
                    Ok((import, preview)) => ImportStage::Asking(import, preview),
                    Err(error) => failed(error),
                };
                session.show_import(stage, cx);
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn choose_for_import(
        &mut self,
        cx: &mut Context<Self>,
        choose: impl FnOnce(&mut ImportChoices),
    ) {
        if let Some(Asking::Import(import)) = &mut self.area_mut::<DataState>().asking {
            choose(&mut import.choices);
            cx.notify();
        }
    }

    /// The user agreed to what the preview says.
    pub fn apply_import(&mut self, cx: &mut Context<Self>) {
        let state = self.area_mut::<DataState>();
        let Some(Asking::Import(asked)) = &mut state.asking else {
            return;
        };
        let ImportStage::Asking(import, preview) = &asked.stage else {
            return;
        };
        let (import, preview, choices) = (import.clone(), preview.clone(), asked.choices);
        asked.stage = ImportStage::Applying;
        cx.notify();
        let (services, settings) = (self.services.clone(), self.settings.clone());
        let applying = cx.background_spawn(async move {
            services.forget_secrets_of(&preview.new_accounts)?;
            let store = |settings: &_| services.settings_file.save(settings);
            let transfer = services.backup.transfer();
            let imported = import.apply(&transfer, &settings, choices, store)?;
            Ok::<_, DataFault>(services.read_again(imported)?)
        });
        // Not kept in the state: whatever happens to the sheet, what was
        // imported has to be taken over.
        cx.spawn(async move |this, cx| {
            let imported = applying.await;
            this.update(cx, |session, cx| {
                let stage = match imported {
                    Ok(adopted) => {
                        let new_accounts = adopted.new_accounts.clone();
                        session.adopt(adopted, cx);
                        ImportStage::Done(new_accounts)
                    }
                    Err(error) => failed(error),
                };
                session.show_import(stage, cx);
            })
            .ok();
        })
        .detach();
    }

    fn show_import(&mut self, stage: ImportStage, cx: &mut Context<Self>) {
        if let Some(Asking::Import(import)) = &mut self.area_mut::<DataState>().asking {
            import.stage = stage;
            cx.notify();
        }
    }

    /// Where the accounts of an import are signed in to: a single one at once,
    /// several from their list.
    pub fn sign_in_to_imported(&mut self, cx: &mut Context<Self>) {
        let state = self.area_mut::<DataState>();
        let Some(Asking::Import(Importing {
            stage: ImportStage::Done(accounts),
            ..
        })) = &state.asking
        else {
            return;
        };
        let accounts = accounts.clone();
        self.close_data_sheet(cx);
        self.show(Page::Accounts, cx);
        if let [alone] = accounts.as_slice() {
            self.repair_account(alone, cx);
        }
    }
}

fn failed(error: DataFault) -> ImportStage {
    tracing::warn!(%error, "nothing was imported");
    ImportStage::Failed(error)
}
