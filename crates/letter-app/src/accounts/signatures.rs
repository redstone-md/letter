use gpui::{Context, Div, div, prelude::*, px};
use letter_accounts::Account;
use letter_core::AddressPattern;
use rust_i18n::t;

use super::details::{Details, part};
use crate::shared::ui::{Button, Chip, dp};

/// The signature that mail from an address carries. `None` is the main address.
fn signature_of(account: &Account, pattern: Option<&AddressPattern>) -> String {
    let own = pattern.and_then(|pattern| {
        let mut own = account.addresses.iter();
        own.find(|own| own.pattern == *pattern)
    });
    own.and_then(|own| own.signature.clone())
        .unwrap_or_else(|| account.signature.clone())
}

impl Details {
    /// The account's signature, and one for each other address that differs.
    pub(super) fn signature_part(&self, account: &Account, cx: &Context<Self>) -> Div {
        let save = Button::new("save-signature", t!("choice.save")).on_click(cx.listener(
            |this, _, _, cx| {
                this.keep_signature(cx);
                this.session.update(cx, |session, cx| {
                    session.inform(t!("choice.saved"), cx);
                });
            },
        ));
        let chip = |index: usize, pattern: Option<AddressPattern>, label: String| {
            let is_current = self.signs == pattern;
            let choose = cx.listener(move |this, _, _, cx| {
                this.show_signature(pattern.clone(), cx);
            });
            Chip::new(("signs", index), label, is_current, choose)
        };
        let others = account
            .addresses
            .iter()
            .map(|own| Some(own.pattern.clone()));
        let chips = std::iter::once(None).chain(others).enumerate();
        let chips = chips.map(|(index, pattern)| {
            let label = pattern
                .clone()
                .map_or(account.address.clone(), String::from);
            chip(index, pattern, label)
        });
        part(t!("choice.signature").into_owned(), cx)
            .when(!account.addresses.is_empty(), |this| {
                this.child(div().flex().flex_wrap().gap(dp(4.)).children(chips))
            })
            .child(
                div()
                    .id("signature")
                    .max_h(px(160.))
                    .overflow_y_scroll()
                    .child(self.signature.clone()),
            )
            .child(div().flex().child(save))
    }

    /// Goes to the signature of another address. What was typed is kept.
    fn show_signature(&mut self, pattern: Option<AddressPattern>, cx: &mut Context<Self>) {
        self.keep_signature(cx);
        let session = self.session.read(cx);
        let Some(account) = session.account(&self.account) else {
            return;
        };
        let text = signature_of(account, pattern.as_ref());
        self.signature
            .update(cx, |field, cx| field.set_text(&text, cx));
        self.signs = pattern;
        cx.notify();
    }

    fn keep_signature(&self, cx: &mut Context<Self>) {
        let text = self.signature.read(cx).text().trim_end().to_owned();
        let session = self.session.read(cx);
        let known = session.account(&self.account);
        if known.is_none_or(|account| signature_of(account, self.signs.as_ref()) == text) {
            return;
        }
        let signs = self.signs.clone();
        self.change(cx, move |account| {
            let Some(pattern) = &signs else {
                return account.signature.clone_from(&text);
            };
            // One that says the same follows the account from now on.
            let differs = (text != account.signature).then(|| text.clone());
            let mut own = account.addresses.iter_mut();
            if let Some(own) = own.find(|own| own.pattern == *pattern) {
                own.signature = differs;
            }
        });
    }
}
