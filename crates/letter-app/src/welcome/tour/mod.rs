//! The tour: a card beside the thing that it speaks of. Nothing is dimmed and
//! nothing is locked.

mod card;
mod spot;
mod targets;

use gpui::{
    App, Bounds, Context, Entity, KeyBinding, Pixels, Window, actions, canvas, div, prelude::*, px,
};

pub use targets::{Target, marked, target};

use self::targets::{Places, Seen};
use crate::{session::Session, shared::motion::Entrance};

actions!(tour, [EndTour]);

pub fn bind_keys(cx: &mut App) {
    // The command field takes Escape first, because it lies deeper.
    let anywhere = Some("Tour && !CommandField");
    cx.bind_keys([KeyBinding::new("escape", EndTour, anywhere)]);
}

pub struct Tour {
    session: Entity<Session>,
    places: Places,
    entrance: Entrance,
}

impl Tour {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, session, cx| {
            let is_running = session.read(cx).tour.stop.is_some();
            if is_running {
                // Later than the change that is being told.
                cx.defer(move |cx| session.update(cx, Session::follow_tour));
            }
            if is_running && !cx.has_global::<Seen>() {
                cx.set_global(Seen::default());
            } else if !is_running && cx.has_global::<Seen>() {
                cx.remove_global::<Seen>();
            }
            cx.notify();
        })
        .detach();
        Self {
            session,
            places: Places::default(),
            entrance: Entrance::default(),
        }
    }

    fn place(&self, target: Target) -> Option<Bounds<Pixels>> {
        self.places.get(&target).copied()
    }

    /// The last child of the window sees where everything before it stands. A
    /// change is drawn in the next frame, and nothing is asked for otherwise.
    fn watch(cx: &Context<Self>) -> impl IntoElement + use<> {
        let tour = cx.weak_entity();
        canvas(
            move |_, window, cx| {
                if !cx.has_global::<Seen>() {
                    return;
                }
                let places = std::mem::take(&mut cx.global_mut::<Seen>().0);
                let tour = tour.clone();
                window.on_next_frame(move |_, cx| {
                    tour.update(cx, |tour, cx| {
                        if tour.places != places {
                            tour.places = places;
                            cx.notify();
                        }
                    })
                    .ok();
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size(px(0.))
    }
}

impl Render for Tour {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stop = self.session.read(cx).tour.stop;
        let layer = div().absolute().top_0().left_0();
        let Some(stop) = stop else {
            self.places.clear();
            return layer;
        };
        // A dialog that the user opened is not part of the tour.
        let is_covered = self.place(Target::Cover).is_some() && self.place(Target::Field).is_none();
        layer
            .when(!is_covered, |layer| {
                layer.children(self.card(stop, window, cx))
            })
            .child(Self::watch(cx))
    }
}
