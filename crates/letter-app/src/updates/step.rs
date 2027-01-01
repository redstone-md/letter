use gpui::{App, Entity, SharedString};
use letter_updates::Installation;
use rust_i18n::t;

use super::words::{fault_words, obstacle_words, opened_words, ready_words};
use crate::{
    session::{
        Session,
        updates::{Placing, UpdateState},
    },
    shared::{
        size::size,
        ui::{Button, ProgressBar, dp},
    },
};

/// Where the update stands, and what the user can do. The line in the window
/// and the settings show the same.
pub struct Step {
    pub text: String,
    pub is_fault: bool,
    /// How many bytes of the file are there, and of how many.
    pub progress: Option<(u64, u64)>,
    pub acts: Vec<Act>,
    /// Letter is being changed, and nobody knows for how long.
    pub is_working: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    News,
    Later,
    Download,
    Stop,
    Install,
    /// The new version stands and has to be started.
    Restart,
    /// The same again after a fault or an obstacle.
    Retry,
}

impl Step {
    /// `None` without an offer.
    pub fn of(state: &UpdateState, installation: Installation) -> Option<Self> {
        let offer = state.offer.as_ref()?;
        let version = offer.version();
        let step = |text: String, acts: &[Act]| Self {
            text,
            is_fault: false,
            progress: None,
            acts: acts.to_vec(),
            is_working: false,
        };
        if let Some(fault) = &state.fault {
            return Some(Self {
                is_fault: true,
                ..step(fault_words(fault), &[Act::Later, Act::Retry])
            });
        }
        if let Some(download) = &state.download {
            let total = offer.size();
            let words = t!(
                "updates.loading",
                version = version,
                received = size(download.received),
                size = size(total)
            );
            return Some(Self {
                progress: Some((download.received, total)),
                ..step(words.into_owned(), &[Act::Stop])
            });
        }
        Some(match &state.placing {
            Placing::Refused(obstacle) => {
                step(obstacle_words(*obstacle), &[Act::Later, Act::Retry])
            }
            Placing::Working => Self {
                is_working: true,
                ..step(t!("updates.working", version = version).into_owned(), &[])
            },
            Placing::Ending(_) => Self {
                is_working: true,
                ..step(t!("updates.ending", version = version).into_owned(), &[])
            },
            Placing::Placed(_) => {
                let text = t!("updates.placed", version = version);
                step(text.into_owned(), &[Act::Later, Act::Restart])
            }
            Placing::Opened(_) => step(opened_words(installation), &[Act::Later, Act::Install]),
            Placing::NotBegun if state.ready.is_some() => {
                let [hint, _] = ready_words(installation);
                let text = format!("{} {hint}", t!("updates.is_ready", version = version));
                step(text, &[Act::News, Act::Later, Act::Install])
            }
            Placing::NotBegun => {
                let text = t!("updates.out", version = version);
                step(text.into_owned(), &[Act::News, Act::Later, Act::Download])
            }
        })
    }
}

impl Step {
    pub fn bar(&self) -> Option<ProgressBar> {
        let (received, total) = self.progress?;
        let bar = ProgressBar::new("update-bar", self.text.clone(), received, total);
        Some(bar.width(dp(160.)))
    }
}

/// The same without its buttons, for a place that only tells.
pub fn update_words(session: &Session) -> Option<String> {
    Some(Step::of(&session.updates, session.installation()?)?.text)
}

impl Act {
    /// The button that goes on is the one that stands out.
    pub fn button(self, session: &Entity<Session>, cx: &App) -> Button {
        let state = session.read(cx);
        let is_ready = state.updates.ready.is_some();
        let (id, label): (_, SharedString) = match self {
            Self::News => ("update-news", t!("updates.act.news").into()),
            Self::Later => ("update-later", t!("updates.act.later").into()),
            Self::Download => ("update-download", t!("updates.act.update").into()),
            Self::Stop => ("update-stop", t!("updates.act.stop").into()),
            Self::Retry => ("update-retry", t!("updates.act.retry").into()),
            Self::Restart => ("update-restart", t!("updates.act.restart_only").into()),
            Self::Install => {
                let installation = state.installation();
                let words = installation.map(|it| ready_words(it).into_iter().nth(1));
                ("update-install", words.flatten().unwrap_or_default().into())
            }
        };
        let act = match self {
            Self::News => Session::show_offered_news,
            Self::Later => Session::put_off_update,
            Self::Stop => Session::stop_download,
            Self::Install => Session::install_update,
            Self::Restart => Session::restart_for_update,
            Self::Retry if is_ready => Session::install_update,
            Self::Download | Self::Retry => Session::download_update,
        };
        let session = session.clone();
        let button = Button::new(id, label).on_click(move |_, _, cx| session.update(cx, act));
        match self {
            Self::Download | Self::Install | Self::Restart => button.primary(),
            _ => button,
        }
    }
}
