use gpui::{Context, Div, div, prelude::*};
use letter_accounts::{AppPassword, SignIn};
use rust_i18n::t;

use super::AccountForm;
use crate::{
    app::registrations::is_built_in,
    shared::{
        ui::{Button, IconName, dp},
        web_page::open_page,
    },
};

impl AccountForm {
    /// The password with its buttons.
    pub(super) fn password_part(&self, form: Div, cx: &Context<Self>) -> Div {
        let is_online = self.session.read(cx).services.is_online;
        let address = self.address.read(cx).text();
        let provider = self.provider(cx);
        let filled = !address.trim().is_empty() && !self.password.read(cx).text().is_empty();
        let connect_label = if self.is_checking {
            t!("account.checking")
        } else {
            t!("account.connect")
        };
        // Known services have one way at most; a company may use either.
        let services: &[SignIn] = match provider {
            Some(provider) if provider.offers_google() => &[SignIn::Google],
            Some(_) => &[],
            None => &[SignIn::Google],
        };
        let choices = services.iter().map(|&service| {
            Button::new(("service", service as usize), Self::service_label(service))
                .icon(IconName::ExternalLink)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choose(Some(service), cx);
                    // Nothing is left to fill in first.
                    if is_built_in(service) {
                        this.connect(cx);
                    }
                }))
        });
        form.children(self.login_part(cx))
            .child(Self::labelled("account.password", &self.password, cx))
            .children(self.refused_part(cx))
            .child(Self::label(t!("account.password_hint").into_owned(), cx))
            .when_some(provider, |this, provider| {
                this.children(Self::app_password(provider.app_password, cx))
            })
            .when(self.shows_servers, |this| this.child(self.servers_part(cx)))
            .child(
                div()
                    .flex()
                    .gap(dp(8.))
                    .child(
                        Button::new("connect", connect_label)
                            .primary()
                            .busy(self.is_checking)
                            .disabled(self.is_checking || !filled || !is_online)
                            .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                    )
                    .child(
                        Button::new("servers", t!("account.servers")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.shows_servers = !this.shows_servers;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .when(!services.is_empty(), |this| {
                this.child(div().flex().gap(dp(8.)).children(choices))
            })
    }

    /// Says which password works and opens the page that creates it.
    pub(super) fn app_password(kind: AppPassword, cx: &Context<Self>) -> Option<Div> {
        let (text, page) = match kind {
            AppPassword::Never => return None,
            AppPassword::WithTwoSteps(page) => (t!("account.app_password_two_steps"), page),
            AppPassword::Always(page) => (t!("account.app_password_always"), page),
        };
        let button = Button::new("app-password", t!("account.app_password_open"))
            .icon(IconName::ExternalLink)
            .on_click(move |_, _, cx| open_page(page, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(Self::label(text.into_owned(), cx))
                .child(div().flex().child(button)),
        )
    }
}
