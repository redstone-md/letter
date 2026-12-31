//! Shows where a link leads before it opens. Mail of a sender who is not
//! confirmed opens nothing by itself (section 6.4).

mod destination;

use gpui::{ClipboardItem, Context, Div, FocusHandle, SharedString, Task, div, prelude::*, px};
use letter_attention::Party;
use letter_mail::{Message, MessageId};
use rust_i18n::t;

use super::{
    Reader,
    dossier::{Seen, Trust},
};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, float_shadow, icon},
        web_page::open_page,
    },
    workspace,
};

pub use destination::{Destination, domain_label};

/// The open question.
pub struct LinkCard {
    message: MessageId,
    who: String,
    trust: Trust,
    pub(super) to: Destination,
    /// `None` while earlier mail is looked through.
    seen: Option<Seen>,
    focus: FocusHandle,
    _looking: Task<()>,
}

impl Reader {
    /// Opens what a mail offers, or shows where it leads first.
    pub(super) fn follow(&mut self, id: MessageId, to: Destination, cx: &mut Context<Self>) {
        let trust = self.trust(id);
        if trust == Trust::Confirmed {
            return self.open_destination(id, &to, cx);
        }
        let sender = self.letter_of(id).and_then(|letter| letter.facts.as_ref());
        let sender = sender.map(|facts| facts.sender.clone());
        let party = sender.as_ref().map(|sender| sender.party.clone());
        let who = sender
            .map(|sender| sender.name)
            .filter(|name| !name.is_empty());
        let looking = self.look_for(id, party, &to, cx);
        self.link_card = Some(LinkCard {
            message: id,
            who: who.or_else(|| self.sender_of(id, cx)).unwrap_or_default(),
            trust,
            to,
            seen: None,
            focus: cx.focus_handle(),
            _looking: looking,
        });
        cx.notify();
    }

    fn look_for(
        &self,
        id: MessageId,
        party: Option<Party>,
        to: &Destination,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let (Some(party), Some(domain)) = (party, to.domain()) else {
            return Task::ready(());
        };
        let reader = self.dossier_reader(cx);
        let looking = cx.background_spawn(async move { reader.seen(&party, &domain, id) });
        cx.spawn(async move |this, cx| {
            let seen = looking.await.unwrap_or_else(|error| {
                tracing::warn!(%error, "earlier links were not looked through");
                Seen::NothingToCompare
            });
            this.update(cx, |this, cx| {
                if let Some(card) = &mut this.link_card {
                    card.seen = Some(seen);
                    cx.notify();
                }
            })
            .ok();
        })
    }

    fn sender_of(&self, id: MessageId, cx: &gpui::App) -> Option<String> {
        let thread = &self.session.read(cx).mail.thread;
        let message = thread.iter().find(|message| message.id == id)?;
        Some(message.from.display_name().to_owned())
    }

    fn open_destination(&mut self, id: MessageId, to: &Destination, cx: &mut Context<Self>) {
        match to {
            Destination::Link { target, .. } => open_page(target, cx),
            Destination::File(index, _) => self.with_message(id, cx, |session, message, cx| {
                session.open_attachment(message, *index, cx);
            }),
        }
    }

    pub(super) fn with_message(
        &self,
        id: MessageId,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Session, &Message, &mut Context<Session>),
    ) {
        self.session.update(cx, |session, cx| {
            let mut thread = session.mail.thread.iter();
            if let Some(message) = thread.find(|message| message.id == id).cloned() {
                act(session, &message, cx);
            }
        });
    }

    fn close_link_card(&mut self, cx: &mut Context<Self>) {
        self.link_card = None;
        cx.notify();
    }

    pub(super) fn show_link_card(
        &self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let card = self.link_card.as_ref()?;
        let palette = Palette::of(cx);
        // Escape must reach the card and not the page below it.
        if !card.focus.contains_focused(window, cx) {
            window.focus(&card.focus, cx);
        }
        let (heading, address) = match &card.to {
            Destination::Link { target, .. } => (domain_label(target), Some(target.clone())),
            Destination::File(_, name) => (name.clone(), None),
        };
        let symbol = if address.is_some() {
            IconName::Link
        } else {
            IconName::Paperclip
        };
        let head = div()
            .flex()
            .items_center()
            .gap(dp(10.))
            .child(icon(symbol, dp(16.), palette.ink))
            .child(div().min_w_0().type_heading().child(heading));
        let sheet = div()
            .id("link-card")
            .role(gpui::Role::Dialog)
            .aria_label(t!("link.title").into_owned())
            .track_focus(&card.focus)
            .on_action(cx.listener(|this, _: &workspace::Dismiss, _, cx| this.close_link_card(cx)))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_link_card(cx)))
            .occlude()
            .w_full()
            .max_w(dp(520.))
            .p(dp(16.))
            .flex()
            .flex_col()
            .gap(dp(8.))
            .rounded(px(10.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .child(
                div()
                    .text_color(palette.muted)
                    .child(t!("link.title").into_owned()),
            )
            .child(head)
            .children(address.map(|address| {
                div()
                    .type_note()
                    .text_color(palette.muted)
                    .max_h(dp(64.))
                    .overflow_hidden()
                    .child(address)
            }))
            .children(card.warnings().into_iter().map(|line| {
                div()
                    .flex()
                    .gap(dp(8.))
                    .child(
                        div()
                            .pt(dp(2.))
                            .child(icon(IconName::Alert, dp(16.), palette.signal)),
                    )
                    .child(div().flex_1().min_w_0().child(line))
            }))
            .child(Self::link_buttons(card, cx));
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_end()
                .justify_center()
                .p(dp(24.))
                .child(sheet),
        )
    }

    fn link_buttons(card: &LinkCard, cx: &Context<Self>) -> Div {
        let (message, to) = (card.message, card.to.clone());
        let copied = match &card.to {
            Destination::Link { target, .. } => Some(target.clone()),
            Destination::File(..) => None,
        };
        let open = match &card.to {
            Destination::Link { .. } => t!("link.open_anyway"),
            Destination::File(..) => t!("link.open_file_anyway"),
        };
        div()
            .pt(dp(4.))
            .flex()
            .flex_wrap()
            .gap(dp(8.))
            .children(copied.map(|target| {
                Button::new("copy-link", t!("link.copy"))
                    .icon(IconName::Copy)
                    .primary()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(target.clone()));
                        this.close_link_card(cx);
                    }))
            }))
            .child(
                Button::new("open-link", open)
                    .icon(IconName::ExternalLink)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.close_link_card(cx);
                        this.open_destination(message, &to, cx);
                    })),
            )
            .child(
                Button::new("close-link", t!("action.close"))
                    .key("Esc")
                    .on_click(cx.listener(|this, _, _, cx| this.close_link_card(cx))),
            )
    }
}

impl LinkCard {
    /// Why it did not open at once, in plain words.
    fn warnings(&self) -> Vec<SharedString> {
        let mut lines = Vec::new();
        if let Destination::Link {
            claims: Some(claims),
            ..
        } = &self.to
        {
            lines.push(t!("link.claims", words = claims).into_owned().into());
        }
        lines.push(trust_words(self.trust).into());
        if self.to.domain().is_some() {
            let line = match &self.seen {
                None => t!("link.looking"),
                Some(Seen::Since(year)) => t!("link.seen", who = self.who, year = year),
                Some(Seen::Never) => t!("link.never_seen", who = self.who),
                Some(Seen::NothingToCompare) => t!("link.nothing_to_compare", who = self.who),
            };
            lines.push(line.into_owned().into());
        }
        lines
    }
}

/// What is said of a sender who is not confirmed. Never "dangerous".
pub fn trust_words(trust: Trust) -> String {
    let key = match trust {
        Trust::Confirmed => "letter.confirmed",
        Trust::Unchecked => "letter.unchecked",
        Trust::Unconfirmed => "letter.unconfirmed",
        Trust::Contradicted => "letter.contradicted",
    };
    t!(key).into_owned()
}
