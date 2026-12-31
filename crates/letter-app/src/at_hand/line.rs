//! The line above the text of an opened mail.

use chrono::Utc;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, RenderOnce, SharedString, Window, div,
    prelude::*,
};
use letter_mail::MessageId;
use rust_i18n::t;

use super::{
    AtHand,
    button::{take, watch_end},
};
use crate::{
    mail::domain_label,
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, icon},
    },
};

#[derive(IntoElement)]
struct AtHandLine {
    id: ElementId,
    offer: AtHand,
    session: Entity<Session>,
}

/// Nothing when its time is over.
pub fn at_hand_line(
    message: MessageId,
    offer: &AtHand,
    session: &Entity<Session>,
) -> Option<AnyElement> {
    let line = AtHandLine {
        id: ("at-hand-line", message.0 as u64).into(),
        offer: offer.clone(),
        session: session.clone(),
    };
    offer.is_fresh(Utc::now()).then(|| line.into_any_element())
}

impl RenderOnce for AtHandLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        watch_end(&self.id, &self.offer, window, cx);
        let palette = Palette::of(cx);
        let id = SharedString::from("take-at-hand");
        let (code, words, button) = match &self.offer {
            AtHand::Code(it) => (
                Some(it.code.shown()),
                t!("at_hand.code_until", time = DateLabel::new(it.until).time()),
                Button::new(id, t!("at_hand.copy"))
                    .icon(IconName::Copy)
                    .key("C"),
            ),
            AtHand::Confirm(link) => (
                None,
                t!("at_hand.confirm_line", domain = domain_label(&link.target)),
                Button::new(id, t!("at_hand.confirm")).icon(IconName::ExternalLink),
            ),
        };
        let is_code = code.is_some();
        let (offer, session) = (self.offer, self.session);
        let button = button
            .small()
            .on_click(move |_, _, cx| take(&offer, &session, cx));
        let words = div()
            .min_w_0()
            .truncate()
            .type_note()
            .text_color(palette.muted)
            .child(words.into_owned());
        div()
            .id(self.id)
            .min_h(dp(40.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .type_body()
            .when(is_code, |this| {
                this.child(icon(IconName::Key, dp(16.), palette.ink))
            })
            .children(code.map(|code| {
                div()
                    .flex_none()
                    .type_heading()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(code)
            }))
            .child(button)
            .child(words)
    }
}
