//! The button of a code or of a link, which goes when its time is over.

use chrono::Utc;
use gpui::{App, ElementId, Entity, FontWeight, SharedString, Task, Window, div, prelude::*, px};
use rust_i18n::t;

use super::AtHand;
use crate::{
    mail::domain_label,
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, icon, inner_ring},
    },
};

/// A chip for the row of a list.
#[derive(IntoElement)]
pub struct AtHandButton {
    id: ElementId,
    offer: AtHand,
    session: Entity<Session>,
    /// Beside an open mail there is only room for the code.
    is_short: bool,
}

impl AtHandButton {
    /// Nothing when its time is over.
    pub fn new(
        id: impl Into<ElementId>,
        offer: &AtHand,
        session: &Entity<Session>,
    ) -> Option<Self> {
        offer.is_fresh(Utc::now()).then(|| Self {
            id: id.into(),
            offer: offer.clone(),
            session: session.clone(),
            is_short: false,
        })
    }

    /// Only a code fits there; the open mail has the button of a link.
    pub fn short(mut self) -> Option<Self> {
        self.is_short = true;
        matches!(self.offer, AtHand::Code(_)).then_some(self)
    }
}

impl AtHand {
    /// What a press does, for those who do not see it.
    pub fn words(&self) -> String {
        match self {
            Self::Code(it) => t!("at_hand.copy_code", code = it.code.shown()).into_owned(),
            Self::Confirm(link) => {
                let domain = domain_label(&link.target);
                t!("at_hand.confirm_at", domain = domain).into_owned()
            }
        }
    }
}

/// Draws the view once more at the moment when the offer ends.
pub(super) fn watch_end(id: &ElementId, offer: &AtHand, window: &mut Window, cx: &mut App) {
    let left = (offer.until() - Utc::now()).to_std().unwrap_or_default();
    let name: ElementId = (id.clone(), SharedString::from(offer.until().to_rfc3339())).into();
    window.use_keyed_state(name, cx, |_, cx| {
        cx.spawn(async move |this: gpui::WeakEntity<Task<()>>, cx| {
            cx.background_executor().timer(left).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
    });
}

/// Copies the code or opens the link. Only a press of the user leads here.
pub(super) fn take(offer: &AtHand, session: &Entity<Session>, cx: &mut App) {
    if !offer.is_fresh(Utc::now()) {
        // The computer slept, and nothing was drawn since.
        session.update(cx, |session, cx| session.inform(t!("at_hand.over"), cx));
        return;
    }
    match offer {
        AtHand::Code(code) => session.update(cx, |session, cx| session.take_code(code, cx)),
        AtHand::Confirm(link) => cx.open_url(&link.target),
    }
}

impl RenderOnce for AtHandButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        watch_end(&self.id, &self.offer, window, cx);
        let palette = Palette::of(cx);
        let words = self.offer.words();
        let (symbol, label, note) = match &self.offer {
            AtHand::Code(it) => (IconName::Copy, it.code.shown(), None),
            AtHand::Confirm(link) => (
                IconName::ExternalLink,
                t!("at_hand.confirm").into_owned(),
                Some(domain_label(&link.target)),
            ),
        };
        let height = if self.is_short { 22. } else { 26. };
        let (offer, session) = (self.offer, self.session);
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(words)
            .h(dp(height))
            .px(dp(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(palette.border_strong)
            .bg(palette.surface)
            .type_body()
            .whitespace_nowrap()
            .hover(|style| style.bg(palette.hover))
            .active(|style| style.bg(palette.selected))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(move |_, _, cx| {
                // The row below would open the message.
                cx.stop_propagation();
                take(&offer, &session, cx);
            })
            .child(icon(symbol, dp(14.), palette.ink))
            .child(div().font_weight(FontWeight::MEDIUM).child(label))
            .children(note.map(|domain| {
                div()
                    .max_w(dp(180.))
                    .truncate()
                    .text_color(palette.muted)
                    .child(domain)
            }))
    }
}
