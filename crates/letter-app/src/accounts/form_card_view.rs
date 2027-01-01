//! How the card with the fields of a mailbox looks.

use gpui::{Context, Div, Entity, SharedString, Window, div, prelude::*, px};
use letter_accounts::{AppPassword, MailProvider};
use rust_i18n::t;

use super::{AccountForm, provider_choice::ProviderChoice};
use crate::shared::{
    palette::Palette,
    ui::{Button, IconButton, IconName, TextField, TypeScale, Working, dp, tall_field},
};

impl AccountForm {
    /// A field with its label, and room for an eye.
    fn boxed(
        label: &str,
        field: &Entity<TextField>,
        eye: Option<IconButton>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(dp(4.))
            .child(Self::label(t!(label).into_owned(), cx))
            .child(tall_field(
                field,
                None,
                eye.map(IntoElement::into_any_element),
                window,
                cx,
            ))
    }

    /// What follows from the address, below it.
    fn address_hint(&self, cx: &Context<Self>) -> Option<String> {
        let choice = self.provider?;
        let address = self.address.read(cx).text();
        if choice.is_open() {
            super::hosting::domain(address)?;
            let known = MailProvider::of_address(address).is_some();
            if let Some(keeper) = self.provider(cx) {
                let words = t!("welcome.own.keeper", service = keeper.name);
                return (!known).then(|| words.into_owned());
            }
            let (imap, smtp) = self.servers_to_ask(cx);
            let (imap, smtp) = (imap.host, smtp.host);
            return Some(if imap == smtp {
                t!("welcome.own.server", host = imap).into_owned()
            } else {
                t!("welcome.own.servers", imap = imap, smtp = smtp).into_owned()
            });
        }
        let wants_own = choice
            .provider()
            .filter(|it| it.hides_login_of("name@another.example"))
            // Nobody who typed one has to be told.
            .is_some_and(|it| !address.contains('@') || it.hides_login_of(address));
        wants_own.then(|| t!("welcome.guide.icloud_address").into_owned())
    }

    pub(super) fn card(&self, window: &Window, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let service = self.service(cx);
        let fields = div()
            .flex()
            .flex_col()
            .gap(dp(12.))
            .child(
                Self::boxed("welcome.guide.address", &self.address, None, window, cx)
                    .children(self.address_hint(cx).map(|words| {
                        // The servers in these words may still change.
                        let sign = Working::new("looking-up", t!("account.checking"));
                        let words = Self::label(words, cx);
                        sign.of_a_server()
                            .in_place_of(self.hosting.is_asking(), words)
                    }))
                    .children(self.elsewhere_part(cx)),
            )
            .map(|this| {
                if service.is_password() {
                    self.card_password(this, window, cx)
                } else {
                    this.child(self.card_browser(service, cx))
                }
            });
        div()
            .p(dp(20.))
            .rounded(px(12.))
            .border_1()
            .border_color(palette.border_strong)
            .bg(palette.raised)
            .type_body()
            .child(fields)
    }

    fn card_password(&self, fields: Div, window: &Window, cx: &Context<Self>) -> Div {
        let provider = self.provider(cx);
        let is_always =
            provider.is_some_and(|it| matches!(it.app_password, AppPassword::Always(_)));
        let label = if is_always {
            "welcome.guide.app_password"
        } else {
            "welcome.guide.password"
        };
        let is_hidden = self.password.read(cx).is_masked();
        let words = if is_hidden {
            t!("welcome.guide.show")
        } else {
            t!("welcome.guide.hide")
        };
        let eye = IconButton::new("show-password", IconName::Eye, words)
            .active(!is_hidden)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.password
                    .update(cx, |field, cx| field.set_masked(!is_hidden, cx));
                cx.notify();
            }));
        let login = self.login_part(cx).map(|_| {
            Self::boxed("account.login", &self.login, None, window, cx)
                .child(Self::label(t!("account.login_hint").into_owned(), cx))
        });
        // What Letter saw by itself is said in the card; what a server said
        // stands beside it.
        let own = self.refusal.as_ref().filter(|it| it.kind.is_none());
        let own = own.map(|refusal| {
            div()
                .id("entry-fault")
                .role(gpui::Role::Alert)
                .type_note()
                .text_color(Palette::of(cx).signal)
                .child(refusal.words.clone())
        });
        fields
            .children(login)
            .child(Self::boxed(label, &self.password, Some(eye), window, cx))
            .child(Self::boxed(
                "welcome.guide.name",
                &self.name,
                None,
                window,
                cx,
            ))
            .when(self.shows_servers, |this| this.child(self.servers_part(cx)))
            .children(own)
            .child(self.card_buttons(cx))
            .child(Self::label(self.card_note(cx), cx))
    }

    fn card_buttons(&self, cx: &Context<Self>) -> Div {
        let is_again = self.refusal.as_ref().is_some_and(|it| it.kind.is_some());
        let label = match (self.is_checking, is_again) {
            (true, _) => t!("welcome.guide.checking"),
            (false, true) => t!("welcome.refused.again"),
            (false, false) => t!("welcome.guide.connect"),
        };
        let is_online = self.session.read(cx).services.is_online;
        let is_open = self.provider.is_some_and(ProviderChoice::is_open);
        div()
            .pt(dp(4.))
            .flex()
            .flex_wrap()
            .gap(dp(8.))
            .child(
                Button::new("connect", label)
                    .primary()
                    .large()
                    .busy(self.is_checking)
                    .disabled(self.is_checking || !is_online || !self.is_filled(cx))
                    .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
            )
            .when(is_open || self.shows_servers, |this| {
                let toggle = cx.listener(|this: &mut Self, _, _, cx| {
                    this.shows_servers = !this.shows_servers;
                    cx.notify();
                });
                this.child(
                    Button::new("servers", t!("welcome.guide.servers"))
                        .large()
                        .quiet()
                        .on_click(toggle),
                )
            })
    }

    fn card_note(&self, cx: &Context<Self>) -> String {
        if !self.session.read(cx).services.is_online {
            return t!("welcome.guide.demo").into_owned();
        }
        if !self.is_checking {
            return t!("welcome.guide.kept").into_owned();
        }
        let host = self.host(cx);
        let service = self.provider(cx).map_or(host.as_str(), |it| it.name);
        t!("welcome.guide.asking", service = service).into_owned()
    }

    pub(super) fn label(text: impl Into<SharedString>, cx: &Context<Self>) -> Div {
        div()
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(text.into())
    }

    pub(super) fn labelled(key: &str, field: &Entity<TextField>, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(dp(4.))
            .child(Self::label(t!(key).into_owned(), cx))
            .child(field.clone())
    }
}
