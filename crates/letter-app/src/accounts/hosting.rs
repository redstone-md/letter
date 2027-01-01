use std::time::Duration;

use gpui::{Context, Task};
use letter_accounts::{Account, MailProvider};

use super::AccountForm;

/// The user is still typing if the address changes within this time.
const PAUSE: Duration = Duration::from_millis(450);

/// Who hosts the domain of the entered address.
#[derive(Default)]
pub struct Hosting {
    domain: String,
    provider: Option<&'static MailProvider>,
    is_asking: bool,
    /// Replacing it cancels the lookup that has not started yet.
    _lookup: Option<Task<()>>,
}

impl Hosting {
    /// What is known about an address, without asking anyone.
    pub fn provider(&self, address: &str) -> Option<&'static MailProvider> {
        MailProvider::of_address(address).or_else(|| {
            self.provider
                .filter(|_| domain(address) == Some(&self.domain))
        })
    }

    /// Whether nobody has answered yet who it is.
    pub fn is_asking(&self) -> bool {
        self.is_asking
    }

    /// The service behind an account that is known already.
    pub fn of(account: &Account) -> Self {
        let provider = MailProvider::of_account(account);
        let known = provider.and(domain(&account.address));
        Self {
            // Without a service, it is looked up like that of a typed address.
            domain: known.unwrap_or_default().to_owned(),
            provider,
            is_asking: false,
            _lookup: None,
        }
    }
}

impl AccountForm {
    /// Looks a company domain up when the user stops typing.
    pub(super) fn look_up(&mut self, cx: &mut Context<Self>) {
        let address = self.address.read(cx).text().trim().to_owned();
        let Some(domain) = domain(&address).map(str::to_owned) else {
            self.hosting = Hosting::default();
            return;
        };
        if domain == self.hosting.domain {
            return;
        }
        let expected = domain.clone();
        let session = self.session.clone();
        let waiting = cx.spawn(async move |form, cx| {
            cx.background_executor().timer(PAUSE).await;
            // The demo answers at once, so the form must not be busy here.
            session.update(cx, |session, cx| {
                session.discover(address, cx, move |found, cx| {
                    form.update(cx, |form, cx| {
                        // An answer may come after the address has changed.
                        if form.hosting.domain == expected {
                            form.hosting.provider = found;
                            form.hosting.is_asking = false;
                            form.propose_servers(cx);
                            cx.notify();
                        }
                    })
                    .ok();
                });
            });
        });
        self.hosting = Hosting {
            domain,
            provider: None,
            is_asking: true,
            _lookup: Some(waiting),
        };
    }
}

/// The domain, as soon as it can be complete.
pub(super) fn domain(address: &str) -> Option<&str> {
    let (_, domain) = address.trim().rsplit_once('@')?;
    let (_, zone) = domain.rsplit_once('.')?;
    (zone.len() > 1).then_some(domain)
}
