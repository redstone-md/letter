//! The services that are offered by name.

use gpui::{Context, Div, Focusable, Window, div, prelude::*};
use letter_accounts::{MailProvider, StampColor};
use rust_i18n::t;

use super::AccountForm;
use crate::shared::ui::{Button, dp};

/// A service offered by name. Which servers it has is known from the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderChoice {
    name: Name,
    /// Ends every address there, if the service has one domain.
    pub ending: &'static str,
    /// Stands for the service where the address does not say who hosts it.
    home: Option<&'static str>,
    /// A key under `connect` that says who this is for.
    hint: Option<&'static str>,
    /// Why this service asks for more than the usual password.
    pub why: Option<&'static str>,
    /// What its stamp shows.
    pub letters: &'static str,
    color: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    Known(&'static str),
    /// The key of a text.
    Text(&'static str),
}

const fn choice(name: Name, ending: &'static str, stamp: (&'static str, usize)) -> ProviderChoice {
    ProviderChoice {
        name,
        ending,
        home: None,
        hint: None,
        why: None,
        letters: stamp.0,
        color: stamp.1,
    }
}

const GMAIL: ProviderChoice = ProviderChoice {
    home: Some("@gmail.com"),
    why: Some("welcome.why.gmail"),
    ..choice(Name::Known("Gmail"), "@gmail.com", ("G", 8))
};
const ICLOUD: ProviderChoice = ProviderChoice {
    home: Some("@icloud.com"),
    why: Some("welcome.why.icloud"),
    ..choice(Name::Known("iCloud"), "@icloud.com", ("iC", 1))
};
const YANDEX: ProviderChoice = ProviderChoice {
    home: Some("@yandex.ru"),
    why: Some("welcome.why.yandex"),
    ..choice(Name::Text("connect.yandex"), "@yandex.ru", ("Я", 5))
};
const MAIL_RU: ProviderChoice = ProviderChoice {
    why: Some("welcome.why.mail_ru"),
    ..choice(Name::Known("Mail.ru"), "@mail.ru", ("M", 0))
};
const SEZNAM: ProviderChoice = ProviderChoice {
    why: Some("welcome.why.seznam"),
    ..choice(Name::Known("Seznam"), "@seznam.cz", ("S", 4))
};
const YAHOO: ProviderChoice = ProviderChoice {
    why: Some("welcome.why.yahoo"),
    ..choice(Name::Known("Yahoo"), "@yahoo.com", ("Y", 3))
};
const EMAIL_PROFI: ProviderChoice = ProviderChoice {
    home: Some("@firma.seznam.cz"),
    hint: Some("connect.own_domain"),
    ..choice(Name::Known("Email Profi"), "", ("EP", 4))
};
const SREALITY: ProviderChoice = ProviderChoice {
    hint: Some("connect.sreality"),
    ..choice(Name::Known("@sreality.cz"), "@sreality.cz", ("Sr", 2))
};
pub(super) const ELSEWHERE: ProviderChoice = ProviderChoice {
    hint: Some("connect.other_hint"),
    ..choice(Name::Text("welcome.where.other"), "", ("…", 7))
};
/// An address on a domain that some service or the user himself looks after.
pub const OWN_DOMAIN: ProviderChoice = choice(Name::Text("welcome.where.own"), "", ("@", 6));

const ON_THE_FORM: [ProviderChoice; 9] = [
    GMAIL,
    ICLOUD,
    YANDEX,
    MAIL_RU,
    SEZNAM,
    YAHOO,
    EMAIL_PROFI,
    SREALITY,
    ELSEWHERE,
];

/// The first question of the setting up. Outlook is missing: signing in there
/// needs a registration that Letter does not have.
pub const TILES: [ProviderChoice; 8] = [
    GMAIL, ICLOUD, YANDEX, MAIL_RU, SEZNAM, YAHOO, OWN_DOMAIN, ELSEWHERE,
];

impl ProviderChoice {
    pub fn provider(self) -> Option<&'static MailProvider> {
        MailProvider::of_address(self.home?)
    }

    /// The same, also for a service that hosts no other domains.
    pub fn service(self) -> Option<&'static MailProvider> {
        self.provider()
            .or_else(|| MailProvider::of_address(self.ending))
    }

    /// Whether the user looks after the domain, or some service that Letter has
    /// no name for.
    pub fn is_open(self) -> bool {
        self.service().is_none()
    }

    pub fn label(self) -> String {
        match self.name {
            Name::Known(name) => name.to_owned(),
            Name::Text(key) => t!(key).into_owned(),
        }
    }

    pub fn color(self) -> StampColor {
        StampColor::ALL.get(self.color).copied().unwrap_or_default()
    }

    /// The tile for an address, as far as the address itself says it.
    pub fn of_address(address: &str) -> Self {
        let Some(provider) = MailProvider::of_address(address) else {
            return OWN_DOMAIN;
        };
        let mut tiles = TILES.into_iter();
        tiles
            .find(|tile| tile.service() == Some(provider))
            .unwrap_or(ELSEWHERE)
    }
}

impl AccountForm {
    /// The services by name, and what the form will do.
    pub(super) fn provider_part(&self, cx: &Context<Self>) -> Div {
        let buttons = ON_THE_FORM.into_iter().enumerate().map(|(index, choice)| {
            let button = Button::new(("provider", index), choice.label())
                .small()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_provider(choice, window, cx);
                }));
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
    pub(super) fn choose_provider(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_finds_its_tile() {
        for (address, tile) in [
            ("ann@gmail.com", GMAIL),
            ("ann@me.com", ICLOUD),
            ("ann@ya.ru", YANDEX),
            ("ann@bk.ru", MAIL_RU),
            ("ann@email.cz", SEZNAM),
            ("ann@gmx.de", ELSEWHERE),
            ("ann@firm.example", OWN_DOMAIN),
        ] {
            assert_eq!(ProviderChoice::of_address(address), tile, "{address}");
        }
        assert!(OWN_DOMAIN.is_open() && ELSEWHERE.is_open());
    }
}
