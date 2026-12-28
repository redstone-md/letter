//! What a page says beside its picture: the links that Tab goes through, and
//! headings, words and pictures for a screen reader, which finds nothing in
//! painted strips.

use std::rc::Rc;

use gpui::{
    AccessibleAction, Bounds, Context, Div, Pixels, Role, Stateful, Task, Window, div, point,
    prelude::*, px, size,
};
use letter_html::{Area, Outline, OutlineItem, OutlineKind};
use rust_i18n::t;

use super::{DesignedLetter, LetterEvent, letter::State};
use crate::mail::link_walk::{FollowLink, LinkWalk, NextLink, PreviousLink};

/// The words of the page in its present layout.
pub(super) struct Reading {
    outline: Rc<Outline>,
    /// Links that lead somewhere: their number in the page and in the outline.
    links: Vec<(usize, usize)>,
    pub walk: LinkWalk,
    _asking: Task<()>,
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            outline: Rc::default(),
            links: Vec::new(),
            walk: LinkWalk::default(),
            _asking: Task::ready(()),
        }
    }
}

impl Reading {
    fn take(&mut self, outline: Outline) {
        let is_link = |item: &OutlineItem| matches!(item.kind, OutlineKind::Link(_));
        let links = outline.items.iter().enumerate();
        let links = links.filter(|(_, item)| is_link(item)).enumerate();
        self.links = links
            .filter(|(_, (_, item))| address(item).is_some() && !item.areas.is_empty())
            .map(|(number, (index, _))| (number, index))
            .collect();
        self.outline = Rc::new(outline);
    }

    pub fn count(&self) -> usize {
        self.links.len()
    }

    fn focused(&self) -> Option<(usize, &OutlineItem)> {
        let (number, index) = self.links.get(self.walk.at()?)?;
        Some((*number, self.outline.items.get(*index)?))
    }
}

fn address(item: &OutlineItem) -> Option<&str> {
    match &item.kind {
        OutlineKind::Link(address) => Some(address.as_str()).filter(|it| !it.is_empty()),
        _ => None,
    }
}

impl DesignedLetter {
    /// Asks again after every layout: areas belong to one of them.
    pub(super) fn read_outline(&mut self, cx: &mut Context<Self>) {
        let Some(page) = &self.page else {
            return;
        };
        let answer = page.outline();
        self.reading._asking = cx.spawn(async move |this, cx| {
            // No answer means that the page failed, and it says so itself.
            if let Ok(outline) = answer.await {
                this.update(cx, |this, cx| {
                    this.reading.take(outline);
                    cx.notify();
                })
                .ok();
            }
        });
    }

    /// What the page says, for its text version.
    pub fn outline(&self) -> Rc<Outline> {
        self.reading.outline.clone()
    }

    /// The address under the pointer, or that of the link the keyboard is on.
    pub fn target(&self) -> Option<&str> {
        let focused = self.reading.focused();
        let focused = focused.and_then(|(_, item)| address(item));
        focused.or(self.hovered.as_deref())
    }

    pub(super) fn follow_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let count = self.reading.count();
        if self.reading.walk.follow(&self.focus, count, window) {
            self.show_ring(cx);
        }
    }

    fn show_ring(&self, cx: &mut Context<Self>) {
        if let Some(page) = &self.page {
            page.focus_link(self.reading.focused().map(|(number, _)| number));
        }
        cx.notify();
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.reading.count();
        if !self.reading.walk.step(forward, count) {
            cx.propagate();
        }
        self.show_ring(cx);
    }

    pub(super) fn next_link(&mut self, _: &NextLink, _: &mut Window, cx: &mut Context<Self>) {
        self.step(true, cx);
    }

    pub(super) fn previous_link(
        &mut self,
        _: &PreviousLink,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step(false, cx);
    }

    pub(super) fn follow_link(&mut self, _: &FollowLink, _: &mut Window, cx: &mut Context<Self>) {
        let focused = self.reading.focused();
        match focused.and_then(|(_, item)| address(item)) {
            Some(address) => cx.emit(LetterEvent::Follow(address.to_owned())),
            None => cx.propagate(),
        }
    }

    /// Scrolls to the link that the last step led to.
    pub(super) fn bring_link(&self, page: Bounds<Pixels>) {
        let first = self.reading.focused().and_then(|(_, item)| around(item));
        if let Some(place) = first.filter(|_| self.reading.walk.take_wish()) {
            self.marks
                .bring(Bounds::new(page.origin + place.origin, place.size));
        }
    }

    /// Elements without a look, where the words stand on the page.
    pub(super) fn nodes(&self, cx: &Context<Self>) -> Vec<Stateful<Div>> {
        if self.state != State::Ready {
            return Vec::new();
        }
        let focused = self.reading.focused().map(|(_, item)| item);
        let items = self.reading.outline.items.iter().enumerate();
        items
            .map(|(index, item)| {
                let is_focused = focused.is_some_and(|focused| std::ptr::eq(focused, item));
                node(index, item, is_focused, cx)
            })
            .collect()
    }
}

fn node(
    index: usize,
    item: &OutlineItem,
    is_focused: bool,
    cx: &Context<DesignedLetter>,
) -> Stateful<Div> {
    let role = match item.kind {
        OutlineKind::Heading(_) => Role::Heading,
        OutlineKind::Text => Role::Paragraph,
        OutlineKind::ListEntry => Role::ListItem,
        OutlineKind::Link(_) => Role::Link,
        OutlineKind::Picture => Role::Image,
    };
    let words = match (&item.kind, item.text.as_str()) {
        (OutlineKind::Picture, "") => t!("pictures.undescribed").into_owned(),
        // A link around a picture without words still leads somewhere.
        (OutlineKind::Link(address), "") => address.clone(),
        (_, words) => words.to_owned(),
    };
    let place = around(item).unwrap_or_default();
    let target = address(item).map(str::to_owned);
    div()
        .id(("read", index))
        .role(role)
        .aria_label(words)
        .absolute()
        .left(place.left())
        .top(place.top())
        .w(place.size.width)
        .h(place.size.height)
        .when_some(level(&item.kind), |this, level| this.aria_level(level))
        .when(is_focused, |this| this.aria_active_descendant())
        .when_some(target, |this, target| {
            let letter = cx.entity().downgrade();
            this.on_a11y_action(AccessibleAction::Click, move |_, _, cx| {
                let follow = LetterEvent::Follow(target.clone());
                letter.update(cx, |_, cx| cx.emit(follow)).ok();
            })
        })
}

fn level(kind: &OutlineKind) -> Option<usize> {
    match kind {
        OutlineKind::Heading(level) => Some(usize::from(*level)),
        _ => None,
    }
}

/// One box around all lines of an item.
fn around(item: &OutlineItem) -> Option<Bounds<Pixels>> {
    let place = |area: &Area| {
        Bounds::new(
            point(px(area.x), px(area.y)),
            size(px(area.width), px(area.height)),
        )
    };
    let lines = item.areas.iter().map(place);
    lines.reduce(|whole, line| whole.union(&line))
}
