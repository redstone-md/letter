use std::time::Duration;

use gpui::{Context, Task};
use letter_accounts::{Endpoint, MailProvider};

use super::AccountForm;

/// The user is still typing if the address changes within this time.
const PAUSE: Duration = Duration::from_millis(450);

/// Who hosts the domain of the entered address.
#[derive(Default)]
pub struct Hosting {
    domain: String,
    provider: Option<&'static MailProvider>,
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

    pub fn name(&self, address: &str) -> Option<&'static str> {
        self.provider(address).map(|provider| provider.name)
    }

    pub fn endpoints(&self, address: &str) -> (Endpoint, Endpoint) {
        self.provider(address).map_or_else(
            || MailProvider::guess(address),
            |provider| provider.endpoints(address),
        )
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
        let waiting = cx.spawn(async move |form, cx| {
            cx.background_executor().timer(PAUSE).await;
            form.update(cx, |form, cx| {
                let this = cx.entity();
                form.session.update(cx, |session, cx| {
                    session.discover(address, cx, move |found, cx| {
                        this.update(cx, |form, cx| {
                            // An answer may come after the address has changed.
                            if form.hosting.domain == expected {
                                form.hosting.provider = found;
                                cx.notify();
                            }
                        });
                    });
                });
            })
            .ok();
        });
        self.hosting = Hosting {
            domain,
            provider: None,
            _lookup: Some(waiting),
        };
    }
}

/// The domain, as soon as it can be complete.
fn domain(address: &str) -> Option<&str> {
    let (_, domain) = address.trim().rsplit_once('@')?;
    let (_, zone) = domain.rsplit_once('.')?;
    (zone.len() > 1).then_some(domain)
}
