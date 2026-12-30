//! Writes everything into one file at a place that the user chooses.

use std::path::PathBuf;

use chrono::{Local, Utc};
use gpui::{AppContext as _, Context};
use letter_core::AppPaths;
use letter_work::Transfer;

use super::{DataFault, DataState};
use crate::session::Session;

impl Session {
    pub fn export_everything(&mut self, cx: &mut Context<Self>) {
        if !self.has_own_data() || self.area_mut::<DataState>().is_exporting {
            return;
        }
        let day = Local::now().date_naive();
        let name = format!("letter-{day}.{}", Transfer::ENDING);
        let answer = cx.prompt_for_new_path(&AppPaths::downloads_dir(), Some(&name));
        cx.spawn(async move |this, cx| {
            let target = match answer.await {
                Ok(Ok(target)) => target,
                // Some desktops have no dialog for files.
                Ok(Err(error)) => {
                    tracing::warn!(%error, "no file dialog, exporting to downloads");
                    Some(AppPaths::downloads_dir().join(name))
                }
                Err(_) => None,
            };
            if let Some(target) = target {
                this.update(cx, |session, cx| session.export_to(target, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub(crate) fn export_to(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let state = self.area_mut::<DataState>();
        (state.is_exporting, state.exported) = (true, None);
        cx.notify();
        let (services, settings) = (self.services.clone(), self.settings.clone());
        let writing = cx.background_spawn(async move {
            // A dialog hands on what was typed, often without an ending.
            let target = if target.extension().is_none() {
                target.with_extension(Transfer::ENDING)
            } else {
                target
            };
            let exported = services
                .backup
                .transfer()
                .export(&settings, &target, Utc::now())?;
            Ok::<_, DataFault>((target, exported))
        });
        cx.spawn(async move |this, cx| {
            let exported = writing.await;
            if let Err(error) = &exported {
                tracing::warn!(%error, "nothing was exported");
            }
            this.update(cx, |session, cx| {
                let state = session.area_mut::<DataState>();
                (state.is_exporting, state.exported) = (false, Some(exported));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
