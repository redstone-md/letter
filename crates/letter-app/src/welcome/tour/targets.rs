//! Where the things of a stop are on screen. They say it themselves while they
//! are drawn, and only while a tour runs.

use std::collections::HashMap;

use gpui::{App, Bounds, Div, Global, Pixels, canvas, div, prelude::*};

use crate::session::TourStop;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    /// The first case of Now.
    Row,
    Done,
    Undo,
    NeedsMe,
    Search,
    /// The open command field.
    Field,
    /// The ground of any open dialog.
    Cover,
    /// The card itself, whose height follows its words.
    Card,
}

impl Target {
    /// What the ring of a stop goes round.
    pub fn of(stop: TourStop) -> Option<Self> {
        match stop {
            TourStop::Row => Some(Self::Row),
            TourStop::Done => Some(Self::Done),
            TourStop::Undo => Some(Self::Undo),
            TourStop::Unclear => Some(Self::NeedsMe),
            TourStop::Search => Some(Self::Search),
            TourStop::End => None,
        }
    }
}

pub type Places = HashMap<Target, Bounds<Pixels>>;

/// What was drawn in this frame so far. It exists while a tour runs.
#[derive(Default)]
pub struct Seen(pub Places);

impl Global for Seen {}

/// Marks its parent as the target, which has to be `relative`.
pub fn target(target: Target, cx: &App) -> Option<impl IntoElement> {
    cx.has_global::<Seen>().then(|| {
        canvas(
            move |bounds, _, cx| {
                cx.global_mut::<Seen>().0.insert(target, bounds);
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    })
}

/// The same around something that takes no children.
pub fn marked(which: Target, element: impl IntoElement, cx: &App) -> Div {
    div()
        .debug_selector(|| format!("tour {which:?}"))
        .relative()
        .child(element)
        .children(target(which, cx))
}
