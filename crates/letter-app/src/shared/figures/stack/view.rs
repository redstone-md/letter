//! The pile as a view of its own: it repaints alone.

use std::{cell::RefCell, rc::Rc, time::Instant};

use gpui::{
    App, Bounds, Context, CursorStyle, EventEmitter, MouseMoveEvent, Pixels, SharedString,
    Subscription, Window, canvas, div, point, prelude::*,
};

use super::{
    super::{level::Level, space::Camera, tones::Tones},
    facts::PileFacts,
    labels::{self, Part},
    paint::{Target, bar, pile},
    pose::{Act, Moves},
    shape::{DEPTH, Shape},
};
use crate::shared::{
    palette::Palette,
    plural::grouped,
    ui::{TypeScale, dp},
};

/// The pointer catches a found sheet from so far.
const CATCH: Pixels = gpui::px(3.);

/// What the user does with the found sheets, by their number in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PileEvent {
    Hovered(Option<usize>),
    Opened(usize),
}

/// The pile of old mail and the found mail in it. The page beside it lists
/// what was found and says what the buttons do; all of that is text.
///
/// It needs a width and a height from its parent, and may be `cached`.
pub struct Pile {
    facts: Rc<PileFacts>,
    shape: Rc<Shape>,
    caption: SharedString,
    moves: Moves,
    hovered: Option<usize>,
    targets: Rc<RefCell<Vec<Target>>>,
    _keys: Subscription,
}

impl EventEmitter<PileEvent> for Pile {}

impl Pile {
    /// `caption` stands beside the number of mails that lie there.
    pub fn new(facts: PileFacts, caption: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        // A key does not wait for a picture. What it starts moves after it.
        let this = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |_, _, cx| {
            this.update(cx, Self::finish).ok();
        });
        Self {
            shape: Rc::new(Shape::of(&facts)),
            facts: Rc::new(facts),
            caption: caption.into(),
            moves: Moves::new(),
            hovered: None,
            targets: Rc::default(),
            _keys: keys,
        }
    }

    /// Other numbers, because more mail was read. They just stand there.
    pub fn show(
        &mut self,
        facts: PileFacts,
        caption: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let caption = caption.into();
        if *self.facts != facts || self.caption != caption {
            self.shape = Rc::new(Shape::of(&facts));
            self.facts = Rc::new(facts);
            self.caption = caption;
            // Numbers in the old list name other mails in the new one.
            self.targets.borrow_mut().clear();
            self.moves.raise(None, self.shape.tabs.len());
            if self.hovered.take().is_some() {
                cx.emit(PileEvent::Hovered(None));
            }
            cx.notify();
        }
    }

    /// The block stands up and the found sheets come out of it.
    pub fn rise(&mut self, cx: &mut Context<Self>) {
        self.start(Act::Rise, cx);
    }

    /// The old mail does not count any more: it sinks, what was found stays.
    pub fn sink(&mut self, cx: &mut Context<Self>) {
        self.start(Act::Sink, cx);
    }

    /// Takes `sink` back.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        self.start(Act::Return, cx);
    }

    fn start(&mut self, act: Act, cx: &mut Context<Self>) {
        self.moves.start(act);
        cx.notify();
    }

    /// Raises the sheet of the row under the pointer or the cursor.
    pub fn raise(&mut self, tab: Option<usize>, cx: &mut Context<Self>) {
        self.moves.raise(tab, self.shape.tabs.len());
        cx.notify();
    }

    /// Ends a move at its result.
    pub fn finish(&mut self, cx: &mut Context<Self>) {
        if self.moves.is_acting() {
            self.moves.finish();
            cx.notify();
        }
    }

    fn point_at(&mut self, tab: Option<usize>, cx: &mut Context<Self>) {
        if tab != self.hovered {
            self.hovered = tab;
            self.raise(tab, cx);
            cx.emit(PileEvent::Hovered(tab));
        }
    }

    /// The mails that still stand, while the groups sink.
    fn standing(&self) -> u64 {
        let pose = self.moves.pose(self.shape.slabs.len(), 0);
        let parts = self.facts.groups.iter().zip(pose.slabs);
        parts
            .map(|(group, share)| (group.count as f64 * f64::from(share)).round() as u64)
            .sum()
    }

    /// The pile as one sentence for screen readers.
    fn sentence(&self) -> String {
        let groups = self.facts.groups.iter();
        let groups = groups.map(|group| format!("{} {}", grouped(group.count), group.name));
        let groups: Vec<_> = groups.collect();
        let total = grouped(self.facts.total());
        format!("{total} {}: {}", self.caption, groups.join(", "))
    }

    fn drawing(&self, level: Level) -> impl IntoElement + use<> {
        let (facts, shape) = (self.facts.clone(), self.shape.clone());
        let targets = self.targets.clone();
        let pose = self.moves.pose(shape.slabs.len(), shape.tabs.len());
        let has_labels = !self.moves.is_acting() && !self.moves.is_sunk();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                let started = Instant::now();
                let tones = Tones::of(&Palette::of(cx));
                let unit = window.rem_size() / 16.;
                let stage = Stage::new(bounds, unit, level);
                *targets.borrow_mut() = if level.is_flat() {
                    bar(&shape, &pose, stage.bounds, &tones, window)
                } else {
                    pile(&shape, &pose, &stage.camera, &tones, window)
                };
                if has_labels {
                    let parts = stage.parts(&shape);
                    let ends = (bounds.left(), bounds.right());
                    labels::paint(&facts, &parts, ends, unit, &tones, window, cx);
                }
                Level::note(started.elapsed(), cx);
            },
        )
        .size_full()
    }
}

/// The room for the pile, above the labels.
struct Stage {
    bounds: Bounds<Pixels>,
    camera: Camera,
    is_flat: bool,
}

impl Stage {
    fn new(bounds: Bounds<Pixels>, unit: Pixels, level: Level) -> Self {
        let height = (bounds.size.height - unit * labels::HEIGHT).max(unit);
        let width = bounds.size.width;
        // The pile fills the width, unless it would grow out of its room.
        let scale = f32::min(width / unit / 1192., height / unit / 240.).min(1.35);
        let center = point(bounds.left() + width * 0.5, bounds.top() + height * 0.7);
        Self {
            bounds: Bounds::new(bounds.origin, gpui::size(width, height)),
            camera: Camera::new(center, scale * unit.as_f32(), DEPTH),
            is_flat: level.is_flat(),
        }
    }

    fn parts(&self, shape: &Shape) -> Vec<Part> {
        let foot = |x: f32| {
            if self.is_flat {
                let share = x / super::shape::LENGTH + 0.5;
                let width = self.bounds.size.width;
                point(self.bounds.left() + width * share, self.bounds.bottom())
            } else {
                self.camera.see([x, 0., 0.])
            }
        };
        let slabs = shape.slabs.iter();
        slabs
            .map(|slab| Part {
                ends: (foot(slab.x).x, foot(slab.x + slab.width).x),
                middle: foot(slab.x + slab.width / 2.),
            })
            .collect()
    }
}

/// The front sheet at a point; those painted later stand further in front.
fn hit(targets: &[Target], at: gpui::Point<Pixels>) -> Option<usize> {
    let hit = targets.iter().rev();
    let mut hit = hit.filter(|target| target.bounds.dilate(CATCH).contains(&at));
    hit.next().map(|target| target.tab)
}

impl Render for Pile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let level = Level::of(window, cx as &App);
        if level != Level::Full {
            self.moves.finish();
        } else if !self.moves.is_resting() {
            self.moves.advance();
            window.request_animation_frame();
        }
        let head = div()
            .h(dp(40.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(10.))
            .child(
                div()
                    .flex_none()
                    .type_title()
                    .text_color(palette.desk_text)
                    .child(grouped(self.standing())),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .type_body()
                    .text_color(palette.desk_muted)
                    .child(self.caption.clone()),
            );
        div()
            .id("pile")
            .role(gpui::Role::Image)
            .aria_label(self.sentence())
            .size_full()
            .flex()
            .flex_col()
            .when(self.hovered.is_some(), |this| {
                this.cursor(CursorStyle::PointingHand)
            })
            .on_any_mouse_down(cx.listener(|this, _, _, cx| this.finish(cx)))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let tab = hit(&this.targets.borrow(), event.position);
                this.point_at(tab, cx);
            }))
            .on_hover(cx.listener(|this, is_over: &bool, _, cx| {
                if !is_over {
                    this.point_at(None, cx);
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(tab) = this.hovered {
                    cx.emit(PileEvent::Opened(tab));
                }
            }))
            .child(head)
            .child(div().flex_1().min_h_0().child(self.drawing(level)))
    }
}
