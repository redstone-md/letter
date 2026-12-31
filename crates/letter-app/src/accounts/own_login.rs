//! Domains that a service only hosts, and whose users sign in there with
//! another address.

use gpui::{App, Context, Div, prelude::*};
use letter_accounts::{Account, Endpoint, MailProvider};
use rust_i18n::t;

use super::{AccountForm, hosting::Hosting};

impl Hosting {
    /// The address for the login field, when an account of such a domain
    /// brings it along.
    pub fn login_to_show(&self, account: &Account) -> String {
        let hides = |it: &&MailProvider| it.hides_login_of(&account.address);
        let provider = self.provider(&account.address).filter(hides);
        let login = provider.and_then(|it| it.login_of(account));
        login.unwrap_or_default()
    }
}

impl AccountForm {
    /// Who hosts the mailbox: known from the address, or else chosen by name.
    pub(super) fn provider(&self, cx: &App) -> Option<&'static MailProvider> {
        let address = self.address.read(cx).text();
        let known = self.hosting.provider(address);
        known.or_else(|| {
            super::hosting::domain(address)?;
            self.provider?.provider()
        })
    }

    /// The servers that follow from what was entered above them.
    pub(super) fn endpoints(&self, cx: &App) -> (Endpoint, Endpoint) {
        let address = self.address.read(cx).text().trim();
        let Some(provider) = self.provider(cx) else {
            return MailProvider::guess(address);
        };
        if provider.hides_login_of(address) {
            let login = provider.complete_login(self.login.read(cx).text());
            if !login.is_empty() {
                return provider.endpoints(&login);
            }
        }
        provider.endpoints(address)
    }

    /// Those that will be asked: what stands in the fields counts more.
    pub(super) fn servers_to_ask(&self, cx: &App) -> (Endpoint, Endpoint) {
        let proposed = self.endpoints(cx);
        let asked = self.servers.read(proposed.clone(), cx);
        asked.unwrap_or(proposed)
    }

    /// Asks for the address at the service, when it is needed and not there.
    pub(super) fn missing_login(&self, cx: &Context<Self>) -> Option<String> {
        let provider = self.provider(cx)?;
        let is_asked = provider.hides_login_of(self.address.read(cx).text());
        if !is_asked || self.servers.has_own_name(cx) {
            return None;
        }
        let login = provider.complete_login(self.login.read(cx).text());
        let is_missing = login.is_empty() || provider.hides_login_of(&login);
        is_missing.then(|| t!("account.login_missing").into_owned())
    }

    /// The field for that address, and what to know about it.
    pub(super) fn login_part(&self, cx: &Context<Self>) -> Option<Div> {
        let address = self.address.read(cx).text();
        let provider = self.provider(cx)?;
        provider.hides_login_of(address).then(|| {
            let hint = Self::label(t!("account.login_hint").into_owned(), cx);
            Self::labelled("account.login", &self.login, cx).child(hint)
        })
    }

    /// For somebody who chose iCloud and typed the address of the Apple
    /// Account, which may be with any other service.
    pub(super) fn elsewhere_part(&self, cx: &Context<Self>) -> Option<Div> {
        let address = self.address.read(cx).text();
        let chosen = self.provider?.provider()?;
        let other = self.hosting.provider(address)?;
        let is_mistaken = chosen.hides_login_of(address) && other != chosen;
        is_mistaken.then(|| {
            let words = t!("account.login_elsewhere", service = other.name);
            Self::label(words.into_owned(), cx)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext};
    use letter_mail::FailureKind;
    use letter_settings::Settings;

    use super::*;
    use crate::{
        app::services::Services,
        session::{Refusal, Session},
        shared::ui::TextField,
    };

    fn write(field: &Entity<TextField>, text: &str, cx: &mut Context<AccountForm>) {
        field.update(cx, |field, cx| field.set_text(text, cx));
    }

    #[gpui::test]
    fn the_form_signs_in_under_the_name_that_icloud_knows(cx: &mut TestAppContext) {
        // The services bring threads of their own.
        cx.executor().allow_parking();
        let home = tempfile::tempdir().expect("a folder");
        let services = Services::in_home(home.path()).expect("services");
        let session = cx.new(|cx| Session::new(Arc::new(services), Settings::default(), cx));
        let form = cx.new(|cx| AccountForm::new(session, cx));
        // The names that stand in the fields, and those that would be used.
        let names = |cx: &mut TestAppContext| {
            cx.run_until_parked();
            form.update(cx, |form, cx| {
                let account = form.account(cx).expect("an account");
                let shown = |index: usize| {
                    let field = form.servers.fields().nth(index).expect("a field");
                    field.read(cx).text().to_owned()
                };
                assert_eq!(shown(1), account.imap.username);
                [account.imap.username, account.smtp.username]
            })
        };

        form.update(cx, |form, cx| write(&form.address, "ann@icloud.com", cx));
        assert_eq!(names(cx), ["ann", "ann@icloud.com"]);

        // As if the domain had been looked up.
        let known = Account::from_address("Ann", "ann@icloud.com").expect("an account");
        let own = Account::new("Ann", "ann@firm.example", known.imap, known.smtp);
        form.update(cx, |form, cx| {
            form.hosting = Hosting::of(&own.expect("an account"));
            write(&form.address, "ann@firm.example", cx);
            assert!(form.missing_login(cx).is_some());
            write(&form.login, "ann@firm.example", cx);
            assert!(form.missing_login(cx).is_some());
            write(&form.login, "ann.home", cx);
            assert!(form.missing_login(cx).is_none());
        });
        assert_eq!(names(cx), ["ann.home", "ann.home@icloud.com"]);

        form.update(cx, |form, cx| {
            let field = form.servers.fields().nth(1).expect("a field").clone();
            write(&field, "another", cx);
        });
        assert_eq!(names(cx), ["another", "ann.home@icloud.com"]);
    }

    #[test]
    fn every_guide_has_its_texts() {
        let homes = [
            "icloud.com",
            "gmail.com",
            "yandex.ru",
            "mail.ru",
            "seznam.cz",
            "yahoo.com",
            "aol.com",
            "fastmail.com",
        ];
        for home in homes {
            let provider = MailProvider::of_address(&format!("ann@{home}")).expect("a service");
            let guide = provider.guide.expect("a guide");
            let steps = guide.steps.iter().map(|step| step.text);
            for key in steps.chain(guide.checks.iter().copied()) {
                assert_ne!(t!(key), key, "no text");
            }
        }
    }

    #[gpui::test]
    fn a_refusal_keeps_what_was_typed(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let home = tempfile::tempdir().expect("a folder");
        let services = Services::in_home(home.path()).expect("services");
        let session = cx.new(|cx| Session::new(Arc::new(services), Settings::default(), cx));
        let form = cx.new(|cx| AccountForm::new(session, cx));
        form.update(cx, |form, cx| {
            form.set_card(true, cx);
            write(&form.address, "ann@icloud.com", cx);
            write(&form.password, "not-this-one", cx);
            let id = form.account(cx).expect("an account").id;
            let refusal = Refusal {
                is_login: true,
                kind: Some(FailureKind::PasswordRefused),
                ..Refusal::of_entry("no")
            };
            form.settle(id, Err(refusal), cx);
            assert_eq!(form.address.read(cx).text(), "ann@icloud.com");
            assert_eq!(form.password.read(cx).text(), "not-this-one");
            let standing = form.standing(cx);
            assert!(standing.refusal.is_some_and(|it| it.is_login));
            let guide = standing.provider.and_then(|it| it.guide);
            let checks = guide.expect("what to check at iCloud").checks;
            assert!(
                checks.iter().all(|key| key.contains("icloud")),
                "{checks:?}"
            );
        });
    }
}
