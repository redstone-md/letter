use gpui::{Context, Div, Focusable, Window, div, prelude::*};
use letter_accounts::MailProvider;
use rust_i18n::t;

use super::AccountForm;
use crate::shared::ui::{Button, dp};

/// A service offered by name. Which servers it has is known from the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderChoice {
    /// `None` is any other mailbox.
    name: Option<&'static str>,
    /// Ends every address there, if the service has one domain.
    ending: &'static str,
    /// Stands for the service where the address does not say who hosts it.
    home: Option<&'static str>,
    /// A key under `connect` that says who this is for.
    hint: Option<&'static str>,
}

const CHOICES: [ProviderChoice; 6] = [
    ProviderChoice {
        name: Some("Gmail"),
        ending: "@gmail.com",
        home: Some("@gmail.com"),
        hint: None,
    },
    ProviderChoice {
        name: Some("iCloud"),
        ending: "@icloud.com",
        home: Some("@icloud.com"),
        hint: None,
    },
    ProviderChoice {
        name: Some("Seznam"),
        ending: "@seznam.cz",
        home: None,
        hint: None,
    },
    ProviderChoice {
        name: Some("Email Profi"),
        ending: "",
        home: Some("@firma.seznam.cz"),
        hint: Some("connect.own_domain"),
    },
    ProviderChoice {
        name: Some("@sreality.cz"),
        ending: "@sreality.cz",
        home: None,
        hint: Some("connect.sreality"),
    },
    ProviderChoice {
        name: None,
        ending: "",
        home: None,
        hint: Some("connect.other_hint"),
    },
];

impl ProviderChoice {
    pub fn provider(self) -> Option<&'static MailProvider> {
        MailProvider::of_address(self.home?)
    }
}

impl AccountForm {
    /// The services by name, and what the form will do.
    pub(super) fn provider_part(&self, cx: &Context<Self>) -> Div {
        let buttons = CHOICES.into_iter().enumerate().map(|(index, choice)| {
            let label = choice
                .name
                .map_or_else(|| t!("connect.other").into_owned(), str::to_owned);
            let button = Button::new(("provider", index), label).small().on_click(
                cx.listener(move |this, _, window, cx| this.choose_provider(choice, window, cx)),
            );
            if self.provider == Some(choice) {
                button.primary()
            } else {
                button
            }
        });
        let hint = self.provider.and_then(|choice| choice.hint);
        div()
            .flex()
            .flex_col()
            .gap(dp(8.))
            .child(Self::label(t!("connect.promise").into_owned(), cx))
            .child(div().flex().flex_wrap().gap(dp(8.)).children(buttons))
            .children(hint.map(|key| Self::label(t!(key).into_owned(), cx)))
    }

    /// Ends the address for the user, who then types only the name before it.
    fn choose_provider(
        &mut self,
        choice: ProviderChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.provider = Some(choice);
        self.choose(None, cx);
        let name = {
            let text = self.address.read(cx).text();
            text.split('@').next().unwrap_or_default().trim().to_owned()
        };
        self.address.update(cx, |field, cx| {
            field.set_text(&format!("{name}{}", choice.ending), cx);
            field.place_cursor(name.len());
        });
        window.focus(&self.address.focus_handle(cx), cx);
    }
}
