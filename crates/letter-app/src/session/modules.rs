use futures::{StreamExt, channel::mpsc};
use gpui::Context;
use letter_modules::{ActionResult, AiOptions, ModuleWatcher};

use super::Session;
use crate::app::services::AI_MODULE;

/// What a module answered about the open conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleOutput {
    Running(String),
    Text {
        title: String,
        text: String,
    },
    /// Text for the reply field. The view takes it and clears the output.
    Reply(String),
}

impl Session {
    pub fn run_module(&mut self, module: String, action: String, cx: &mut Context<Self>) {
        let Some(message) = self
            .open_messages()
            .iter()
            .rfind(|message| !message.outgoing)
            .or(self.open_messages().last())
            .cloned()
        else {
            return;
        };
        let host = self.services.modules.clone();
        let Some(definition) = self
            .services
            .manifests()
            .iter()
            .find(|manifest| manifest.id == module)
            .and_then(|manifest| manifest.action(&action).cloned())
        else {
            return;
        };
        self.module_output = Some(ModuleOutput::Running(definition.title.clone()));
        cx.notify();
        let work = async move { Ok(host.run(&module, &action, &message).await?) };
        self.run(work, cx, move |session, text, _| {
            // The user may have opened another conversation meanwhile.
            if !matches!(session.module_output, Some(ModuleOutput::Running(_))) {
                return;
            }
            session.module_output = text.map(|text| match definition.result {
                ActionResult::Text => ModuleOutput::Text {
                    title: definition.title,
                    text,
                },
                ActionResult::Reply => ModuleOutput::Reply(text),
            });
        });
    }

    pub fn close_module_output(&mut self, cx: &mut Context<Self>) {
        self.module_output = None;
        cx.notify();
    }

    pub fn set_module_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        self.services.modules.set_enabled(id, enabled);
        self.change_settings(cx, |settings| {
            if enabled {
                settings.modules.enabled.insert(id.to_owned());
            } else {
                settings.modules.enabled.remove(id);
            }
        });
    }

    pub fn configure_ai(&mut self, base_url: &str, model: &str, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            let options = settings
                .modules
                .options
                .entry(AI_MODULE.to_owned())
                .or_default();
            options.insert("base-url".into(), base_url.trim().to_owned());
            options.insert("model".into(), model.trim().to_owned());
        });
        self.services.ai.configure(self.ai_options());
    }

    pub fn ai_options(&self) -> AiOptions {
        AiOptions::from_settings(self.settings.modules.options.get(AI_MODULE))
    }

    /// Picks up modules that are added, changed or removed while running.
    pub(super) fn watch_modules(&mut self, cx: &mut Context<Self>) {
        // The demo leaves no files behind, not even an empty directory.
        if !self.services.is_online {
            return;
        }
        let (changed, mut changes) = mpsc::unbounded();
        let directory = self.services.paths.modules_dir();
        let watcher = ModuleWatcher::start(&directory, move || {
            changed.unbounded_send(()).ok();
        });
        match watcher {
            Ok(watcher) => self.module_watcher = Some(watcher),
            // New modules then need a restart. Without modules nobody misses it.
            Err(error) if self.settings.modules.enabled.is_empty() => {
                tracing::warn!(%error, "modules are not watched");
                return;
            }
            Err(error) => return self.report(error),
        }
        cx.spawn(async move |this, cx| {
            while changes.next().await.is_some() {
                // Copying a module raises many events; one scan covers them.
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
                while changes.try_recv().is_ok() {}
                let rescanned = this.update(cx, |session, cx| {
                    session.services.modules.rescan();
                    cx.notify();
                });
                if rescanned.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
