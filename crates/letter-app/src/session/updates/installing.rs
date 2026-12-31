//! Puts the downloaded version in place, but never while something is under way
//! that an end of Letter would cut.

use std::{path::PathBuf, time::Duration};

use gpui::Context;
use letter_updates::{Handover, Installation, UpdateError, install};

use crate::{
    app::presence::Wish,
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
    /// The new version stands, and Letter ends as soon as it may.
    Ending,
    /// The system has opened this file, and the user goes on there.
    Opened(PathBuf),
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
        let Some(updater) = &self.services.updates else {
            return;
        };
        if matches!(self.updates.placing, Placing::Working | Placing::Ending) {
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
            let handing = runtime.spawn(async move {
                // Hours may lie between the download and this moment.
                let Some(file) = updates.ready().await? else {
                    return Ok(None);
                };
                let installing = tokio::task::spawn_blocking(move || install(&file, installation));
                let handover = installing.await.unwrap_or_else(|error| {
                    std::panic::resume_unwind(error.into_panic());
                });
                handover.map(Some)
            });
            let handed = handing.await;
            this.update(cx, |session, cx| match handed {
                Ok(handed) => session.follow_handover(handed, cx),
                Err(error) => {
                    tracing::error!(%error, "the installation ended early");
                    session.place(Placing::NotBegun, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn place(&mut self, placing: Placing, cx: &mut Context<Self>) {
        self.updates.placing = placing;
        cx.notify();
    }

    fn follow_handover(
        &mut self,
        handed: Result<Option<Handover>, UpdateError>,
        cx: &mut Context<Self>,
    ) {
        match handed {
            Ok(Some(Handover::End)) => self.end_for_update(Wish::Quit, cx),
            Ok(Some(Handover::StartAgain(program))) => {
                self.end_for_update(Wish::StartAgain(program), cx);
            }
            Ok(Some(Handover::Open(file))) => {
                cx.open_with_system(&file);
                self.place(Placing::Opened(file), cx);
            }
            Ok(Some(Handover::Show(file))) => {
                cx.reveal_path(&file);
                self.place(Placing::NotBegun, cx);
            }
            Ok(None) => {
                // The file is gone, or no longer the one that was checked.
                self.updates.ready = None;
                self.place(Placing::NotBegun, cx);
            }
            Err(error) => {
                tracing::warn!(%error, "the new version was not put in place");
                self.updates.fault = Some(error);
                self.place(Placing::NotBegun, cx);
            }
        }
    }

    /// A letter may have been sent while the files were copied. It goes out
    /// before Letter ends.
    fn end_for_update(&mut self, wish: Wish, cx: &mut Context<Self>) {
        self.place(Placing::Ending, cx);
        cx.spawn(async move |this, cx| {
            loop {
                let is_free = this.read_with(cx, |session, _| session.obstacle().is_none());
                if is_free.unwrap_or(true) {
                    break;
                }
                cx.background_executor().timer(WAITING).await;
            }
            this.update(cx, |session, _| {
                if let Some(wishes) = &session.presence.wishes {
                    let _closed = wishes.unbounded_send(wish);
                }
            })
            .ok();
        })
        .detach();
    }
}
