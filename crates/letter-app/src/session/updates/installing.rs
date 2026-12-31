//! Puts the downloaded version in place, but never while something is under way
//! that an end of Letter would cut.

use std::{path::PathBuf, time::Duration};

use gpui::Context;
use letter_updates::{Handover, Installation, UpdateError};

use super::UpdateState;
use crate::{
    bulk::Running,
    session::{Session, data::DataState, writing::leaves_soon},
};

/// So often Letter looks whether it may end.
const WAITING: Duration = Duration::from_secs(1);

/// What has to be finished first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// A letter is on its way to a server.
    Letter,
    /// Many mails are being changed.
    Changes,
    /// An export, an import or a copy.
    Data,
}

/// How far the file is on its way into place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Placing {
    #[default]
    NotBegun,
    /// The user asked for it and has to finish something first.
    Refused(Obstacle),
    Working,
    /// The new version stands, and Letter ends as soon as it may. What stands
    /// here starts afterwards.
    Ending(Option<PathBuf>),
    /// The same, but the user stayed because of a letter.
    Placed(Option<PathBuf>),
    /// The system has opened this file, and the user goes on there.
    Opened(PathBuf),
}

impl UpdateState {
    /// The program that shall run after this one.
    pub fn successor(&self) -> Option<PathBuf> {
        match &self.placing {
            Placing::Ending(program) => program.clone(),
            _ => None,
        }
    }
}

impl Session {
    pub fn installation(&self) -> Option<Installation> {
        let updater = self.services.updates.as_ref()?;
        Some(updater.updates.installation())
    }

    /// What an end of Letter would cut now.
    pub(super) fn obstacle(&self) -> Option<Obstacle> {
        let is_data_busy = self
            .area::<DataState>()
            .is_some_and(|state| state.is_exporting || state.is_copying || !state.may_close());
        let is_changing = self.area::<Running>().is_some_and(Running::is_going_on);
        if self.writing.unsent.iter().any(leaves_soon) {
            Some(Obstacle::Letter)
        } else if is_data_busy {
            Some(Obstacle::Data)
        } else {
            is_changing.then_some(Obstacle::Changes)
        }
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        let (Some(updater), Some(offer)) = (&self.services.updates, &self.updates.offer) else {
            return;
        };
        let version = offer.version().clone();
        if self.updates.is_placing() {
            return;
        }
        let (updates, runtime) = (
            updater.updates.clone(),
            self.services.runtime.handle().clone(),
        );
        let installation = updates.installation();
        let ends_letter = installation.is_replaced_by_letter();
        self.updates.fault = None;
        if let Some(obstacle) = self.obstacle().filter(|_| ends_letter) {
            self.updates.placing = Placing::Refused(obstacle);
            return cx.notify();
        }
        self.updates.placing = Placing::Working;
        cx.notify();
        let saving = ends_letter.then(|| self.save_before_end(cx));
        cx.spawn(async move |this, cx| {
            if let Some(saving) = saving
                && !saving.await
            {
                // The question about the letters that would be lost is there.
                this.update(cx, |session, cx| session.place(Placing::NotBegun, cx))
                    .ok();
                return;
            }
            // Hours may lie between the download and this moment.
            let holding = runtime.spawn(async move { updates.hold().await });
            let handed = match holding.await {
                Ok(Ok(Some(held))) => {
                    let placing = this.read_with(cx, |session, _| {
                        let updater = session.services.updates.as_ref()?;
                        Some(updater.place(held))
                    });
                    let Ok(Some(placing)) = placing else { return };
                    placing
                        .await
                        .unwrap_or_else(|error| Err(ended_early(error)))
                }
                Ok(Ok(None)) => Err(UpdateError::Gone { version }),
                Ok(Err(error)) => Err(error),
                Err(error) => Err(ended_early(error)),
            };
            this.update(cx, |session, cx| session.follow_handover(handed, cx))
                .ok();
        })
        .detach();
    }

    fn place(&mut self, placing: Placing, cx: &mut Context<Self>) {
        self.updates.place(placing);
        cx.notify();
    }

    fn follow_handover(&mut self, handed: Result<Handover, UpdateError>, cx: &mut Context<Self>) {
        match handed {
            Ok(Handover::End) => self.end_for_update(None, cx),
            Ok(Handover::StartAgain(program)) => self.end_for_update(Some(program), cx),
            Ok(Handover::Open(file)) => {
                cx.open_with_system(&file);
                self.place(Placing::Opened(file), cx);
            }
            Ok(Handover::Show(file)) => {
                cx.reveal_path(&file);
                self.place(Placing::NotBegun, cx);
            }
            Err(error) => {
                tracing::warn!(%error, "the new version was not put in place");
                if matches!(error, UpdateError::Gone { .. }) {
                    self.updates.ready = None;
                }
                self.updates.fault = Some(error);
                self.place(Placing::NotBegun, cx);
            }
        }
    }

    /// A letter may have been sent while the files were copied. It goes out
    /// before Letter ends.
    fn end_for_update(&mut self, successor: Option<PathBuf>, cx: &mut Context<Self>) {
        self.place(Placing::Ending(successor), cx);
        cx.spawn(async move |this, cx| {
            loop {
                let is_free = this.read_with(cx, |session, _| session.obstacle().is_none());
                if is_free.unwrap_or(true) {
                    break;
                }
                cx.background_executor().timer(WAITING).await;
            }
            this.update(cx, |session, _| {
                // The user may have decided to stay meanwhile.
                if matches!(session.updates.placing, Placing::Ending(_)) {
                    session.ask_to_quit();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The user goes on with a letter. A later end is then only an end.
    pub(in crate::session) fn stay_before_update(&mut self) {
        if let Placing::Ending(program) = &self.updates.placing {
            let program = program.clone();
            self.updates.place(Placing::Placed(program));
        }
    }

    /// "Restart", after the user had stayed.
    pub fn restart_for_update(&mut self, cx: &mut Context<Self>) {
        if let Placing::Placed(program) = &self.updates.placing {
            let program = program.clone();
            self.end_for_update(program, cx);
        }
    }
}

fn ended_early(error: impl std::fmt::Display) -> UpdateError {
    UpdateError::Tool {
        program: "the installation",
        reason: error.to_string(),
    }
}
