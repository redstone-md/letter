//! Tab goes through the links of a text version, as it does on a painted page.

use std::rc::Rc;

use gpui::{
    AnyElement, App, BorderStyle, Context, ElementId, SharedString, TextLayout, Window, canvas,
    div, outline, prelude::*, px,
};
use letter_core::{Alternative, AlternativeKind};
use letter_html::Outline;
use letter_mail::MessageId;

use super::{
    Reader,
    link_card::Destination,
    link_walk::{FollowLink, LINKS, LinkWalk, NextLink, PreviousLink},
    marked_text::lines_of,
    signs::Signs,
    wire::Wire,
};
use crate::shared::palette::Palette;

/// Takes the words of a link and where it leads.
type Open = Rc<dyn Fn(&str, &str, &mut App)>;
type Point = Rc<dyn Fn(Option<&str>, &mut App)>;

/// Words whose links Tab goes through.
#[derive(IntoElement)]
pub struct TextLinks {
    pub id: ElementId,
    pub words: AnyElement,
    pub text: SharedString,
    pub layout: TextLayout,
    pub signs: Rc<Signs>,
    pub wire: Wire,
    /// Asks before a link opens.
    pub open: Open,
    /// Tells where the link leads that the keyboard is on.
    pub point: Point,
}

impl RenderOnce for TextLinks {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.signs.count();
        if count == 0 {
            return self.words;
        }
        let (signs, point) = (self.signs, self.point);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
            (cx.focus_handle(), LinkWalk::default())
        });
        let focus = state.read(cx).0.clone();
        let has_changed = state.update(cx, |(focus, walk), _| walk.follow(focus, count, window));
        let at = state.read(cx).1.at();
        if has_changed {
            let (signs, point) = (signs.clone(), point.clone());
            cx.defer(move |cx| point(at.and_then(|at| signs.address(at)), cx));
        }
        let step = {
            let (state, signs) = (state.clone(), signs.clone());
            move |forward: bool, cx: &mut App| {
                let at = state.update(cx, |(_, walk), cx| {
                    walk.step(forward, count);
                    cx.notify();
                    walk.at()
                });
                point(at.and_then(|at| signs.address(at)), cx);
                if at.is_none() {
                    cx.propagate();
                }
            }
        };
        let back = step.clone();
        let ring = at.and_then(|at| signs.range(at)).map(|range| {
            let (layout, text) = (self.layout, self.text.clone());
            let (state, wire) = (state.clone(), self.wire);
            canvas(
                |_, _, _| {},
                move |_, (), window, cx| {
                    let lines = lines_of(&layout, &text, &range);
                    if let Some(first) = lines.first().filter(|_| state.read(cx).1.take_wish()) {
                        wire.bring(*first);
                    }
                    let accent = Palette::of(cx).accent;
                    for line in lines {
                        let ring = outline(line.dilate(px(2.)), accent, BorderStyle::Solid);
                        window.paint_quad(ring.border_widths(px(2.)).corner_radii(px(3.)));
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full()
        });
        let (open, text) = (self.open, self.text);
        div()
            .id(self.id)
            .key_context(LINKS)
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .on_action(move |_: &NextLink, _, cx| step(true, cx))
            .on_action(move |_: &PreviousLink, _, cx| back(false, cx))
            .on_action(
                move |_: &FollowLink, _, cx| match at.and_then(|at| signs.link(at, &text)) {
                    Some((words, address)) => open(words, address, cx),
                    None => cx.propagate(),
                },
            )
            .child(self.words)
            .children(ring)
            .into_any_element()
    }
}

impl Reader {
    /// Headings and links of the text version, looked for once.
    pub(super) fn signs_of(
        &mut self,
        message: MessageId,
        shown: &Alternative,
        cx: &App,
    ) -> Rc<Signs> {
        let page = self.letters.open_page(message);
        let outline = page.map(|page| page.read(cx).outline()).unwrap_or_default();
        let known = self.letters.signs.get(&message);
        if let Some(known) = known.filter(|known| known.is_of(shown, &outline)) {
            return known.signs.clone();
        }
        let signs = Rc::new(Signs::of(shown, &outline));
        let known = KnownSigns {
            outline,
            text: (shown.kind, shown.text.len()),
            signs: signs.clone(),
        };
        self.letters.signs.insert(message, known);
        signs
    }

    /// What the links of a text do, for `TextLinks`.
    pub(super) fn link_acts(message: MessageId, cx: &Context<Self>) -> (Open, Point) {
        let (reader, pointing) = (cx.entity().downgrade(), cx.entity().downgrade());
        let open = move |words: &str, address: &str, cx: &mut App| {
            // The words may name another address than the one behind them.
            let to = Destination::link(address, Some(words));
            reader
                .update(cx, |this, cx| this.follow(message, to, cx))
                .ok();
        };
        let point = move |address: Option<&str>, cx: &mut App| {
            let address = address.map(str::to_owned);
            pointing
                .update(cx, |this, cx| {
                    if this.letters.pointed != address {
                        this.letters.pointed = address;
                        cx.notify();
                    }
                })
                .ok();
        };
        (Rc::new(open), Rc::new(point))
    }
}

/// What was found before, and in what.
pub struct KnownSigns {
    outline: Rc<Outline>,
    text: (AlternativeKind, usize),
    signs: Rc<Signs>,
}

impl KnownSigns {
    fn is_of(&self, shown: &Alternative, outline: &Rc<Outline>) -> bool {
        Rc::ptr_eq(&self.outline, outline) && self.text == (shown.kind, shown.text.len())
    }
}
