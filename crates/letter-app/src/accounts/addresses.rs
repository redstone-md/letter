use gpui::{Context, Div, ElementId, SharedString, div, prelude::*};
use letter_accounts::{Account, OwnAddress};
use rust_i18n::t;

use super::details::{Details, hint, part};
use crate::{
    attention::TextLink,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{Button, IconButton, IconName, TypeScale, dp, icon},
    },
};

impl Details {
    /// *My addresses*: under which names this mailbox reaches the user. They
    /// decide what counts as addressed to me and what can be written from.
    pub(super) fn address_part(&self, account: &Account, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let main = line(account.address.clone(), account.name.clone(), cx)
            .child(note(t!("choice.main_address").into_owned(), cx));
        let main = div()
            .child(main)
            .children(self.for_new_mail("main", &account.address, cx));
        let others = account.addresses.iter().enumerate().map(|(index, own)| {
            let pattern = own.pattern.clone();
            let remove = IconButton::new(
                ("remove-address", index),
                IconName::Close,
                t!("choice.remove_address"),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let pattern = pattern.clone();
                this.change(cx, move |account| account.remove_address(&pattern));
            }));
            let address = String::from(own.pattern.clone());
            let for_new = self.for_new_mail(("own", index), &address, cx);
            div()
                .child(line(address, own.name.clone(), cx).child(remove))
                .children(for_new)
        });
        let proposals = self.proposals.iter().enumerate().map(|(index, proposal)| {
            let uses = u64::from(proposal.delivered.saturating_add(proposal.sent));
            let (mine, other) = (proposal.email.clone(), proposal.email.clone());
            line(proposal.email.clone(), plural("choice.seen_in", uses), cx)
                .child(
                    Button::new(("confirm-address", index), t!("choice.mine"))
                        .small()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.accept_address(&mine, "", cx);
                        })),
                )
                .child(
                    IconButton::new(
                        ("decline-address", index),
                        IconName::Close,
                        t!("choice.not_mine"),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.proposals.retain(|proposal| proposal.email != other);
                        let other = other.clone();
                        this.change(cx, move |account| account.decline_address(&other));
                    })),
                )
        });
        let has_text = !self.new_address.read(cx).text().trim().is_empty();
        part(t!("choice.addresses").into_owned(), cx)
            .child(hint(t!("choice.addresses_hint").into_owned(), cx))
            .child(main)
            .children(others)
            .when(!self.proposals.is_empty(), |this| {
                this.child(
                    div()
                        .pt(dp(4.))
                        .type_note()
                        .text_color(palette.muted)
                        .child(t!("choice.proposed").into_owned()),
                )
            })
            .children(proposals)
            .child(self.new_address.clone())
            .child(
                div()
                    .flex()
                    .gap(dp(8.))
                    .child(div().flex_1().child(self.new_name.clone()))
                    .child(
                        Button::new("add-address", t!("choice.add"))
                            .disabled(!has_text)
                            .on_click(cx.listener(|this, _, _, cx| this.add_address(cx))),
                    ),
            )
    }

    /// The address that new mail leaves from, or the way to make it that one.
    fn for_new_mail(
        &self,
        id: impl Into<ElementId>,
        address: &str,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let session = self.session.read(cx);
        // Nobody can write from a whole domain.
        session.account_with(address)?;
        let main = session.settings.writing.main_address.as_deref();
        let first = session.accounts.first().map(|first| first.address.as_str());
        let is_main = main
            .or(first)
            .is_some_and(|main| main.eq_ignore_ascii_case(address));
        // Under the address, which has little room as it is.
        let below = div().pl(dp(24.)).pb(dp(4.)).flex().type_note();
        if is_main {
            let words = t!("choice.for_new_mail").into_owned();
            return Some(below.child(note(words, cx)));
        }
        let address = address.to_owned();
        let choose = cx.listener(move |this, _, _, cx| {
            let address = address.clone();
            this.session.update(cx, |session, cx| {
                session.change_settings(cx, |settings| {
                    settings.writing.main_address = Some(address);
                });
            });
        });
        let link = TextLink::new(id, t!("choice.use_for_new"), choose);
        Some(below.child(link))
    }

    pub(super) fn add_address(&mut self, cx: &mut Context<Self>) {
        let address = self.new_address.read(cx).text().trim().to_owned();
        let name = self.new_name.read(cx).text().trim().to_owned();
        if self.accept_address(&address, &name, cx) {
            for field in [&self.new_address, &self.new_name] {
                field.update(cx, |field, cx| field.set_text("", cx));
            }
        }
    }

    fn accept_address(&mut self, address: &str, name: &str, cx: &mut Context<Self>) -> bool {
        let known = self.session.read(cx).account(&self.account).cloned();
        let checked = OwnAddress::new(address).and_then(|own| {
            let mut before = known.iter().flat_map(|account| &account.addresses);
            let before = before.find(|before| before.pattern == own.pattern);
            let own = OwnAddress {
                name: name.to_owned(),
                signature: before.and_then(|before| before.signature.clone()),
                ..own
            };
            // The same check again, on a copy, so that the answer is known now.
            known.map_or(Ok(()), |mut account| account.set_address(own.clone()))?;
            Ok(own)
        });
        match checked {
            Ok(own) => {
                self.proposals.retain(|it| !own.pattern.matches(&it.email));
                self.change(cx, move |account| {
                    if let Err(error) = account.set_address(own.clone()) {
                        tracing::warn!(%error, "an address is not kept");
                    }
                });
                true
            }
            Err(error) => {
                self.report(error, cx);
                false
            }
        }
    }
}

fn line(address: String, name: String, cx: &Context<Details>) -> Div {
    let palette = Palette::of(cx);
    div()
        .min_h(dp(28.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .child(icon(IconName::Addresses, dp(16.), palette.ink))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(address)),
        )
        .child(note(name, cx))
}

fn note(text: String, cx: &Context<Details>) -> Div {
    div()
        .flex_none()
        .type_note()
        .text_color(Palette::of(cx).muted)
        .child(text)
}
