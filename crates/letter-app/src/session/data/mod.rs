//! Taking everything along: exports, imports, and going back to a copy.

mod adopting;
mod exporting;
mod folder;
mod going_back;
mod importing;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use gpui::{AppContext as _, Context, Task};
use letter_accounts::SecretError;
use letter_work::{Exported, TransferError};

pub use going_back::{BackStage, GoingBack};
pub use importing::{ImportStage, Importing};

use super::Session;
use crate::shared::motion::leaving_time;

/// What the sheet above the settings asks about, and what the page tells.
#[derive(Default)]
pub struct DataState {
    pub is_exporting: bool,
    /// The last export since the start.
    pub exported: Option<Result<(PathBuf, Exported), DataFault>>,
    /// The first copy into a folder that was just chosen.
    pub copying: Option<Result<(), DataFault>>,
    pub is_copying: bool,
    pub asking: Option<Asking>,
    /// `asking` stays a moment longer, so that the sheet can leave.
    pub is_open: bool,
    /// Reads for the sheet. It ends with it.
    reading: Option<Task<()>>,
}

pub enum Asking {
    Import(Importing),
    GoBack(GoingBack),
}

/// Why nothing was exported, imported or copied.
#[derive(Debug, thiserror::Error)]
pub enum DataFault {
    #[error(transparent)]
    Transfer(#[from] TransferError),
    /// A password that an earlier account left could not be removed. The new
    /// one would sign in with it at the servers that the file names.
    #[error(transparent)]
    Secret(#[from] SecretError),
}

impl DataState {
    /// What is being written now is not left half way.
    pub fn may_close(&self) -> bool {
        !matches!(
            self.asking,
            Some(
                Asking::Import(Importing {
                    stage: ImportStage::Applying,
                    ..
                }) | Asking::GoBack(GoingBack {
                    stage: BackStage::Working,
                    ..
                })
            )
        )
    }
}

impl Session {
    /// Whether this Letter has data that is worth a copy. The demo leaves no
    /// files behind.
    pub fn has_own_data(&self) -> bool {
        self.services.is_online
    }

    pub fn close_data_sheet(&mut self, cx: &mut Context<Self>) {
        let state = self.area_mut::<DataState>();
        if state.may_close() {
            self.leave_data_sheet(cx);
        }
    }

    fn leave_data_sheet(&mut self, cx: &mut Context<Self>) {
        let state = self.area_mut::<DataState>();
        (state.is_open, state.reading) = (false, None);
        cx.notify();
        let leaving = leaving_time(cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(leaving).await;
            let gone = this.update(cx, |session, _| {
                let state = session.area_mut::<DataState>();
                (!state.is_open).then(|| state.asking.take())
            });
            // It may hold an unpacked file, which goes with it.
            cx.background_spawn(async move { drop(gone) }).await;
        })
        .detach();
    }
}
