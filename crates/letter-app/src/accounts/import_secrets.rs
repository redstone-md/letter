//! Passwords that other programs saved, read only when the user says so.

use gpui::{App, AppContext, Context};
use letter_import::{FoundSecrets, ImportService, SecretReadError};
use secrecy::{ExposeSecret, SecretString};

use super::import_list::{ImportList, Secrets};

/// What the reading of each program gave.
pub(super) type FromPrograms = Vec<(&'static str, Result<FoundSecrets, SecretReadError>)>;

impl ImportList {
    /// Programs with the password of a chosen mailbox that has none here.
    pub(super) fn password_sources(&self, cx: &App) -> Vec<&'static str> {
        let mut sources: Vec<&'static str> = Vec::new();
        for known in self.open(cx) {
            if known.has_password && known.is_empty(cx) && !sources.contains(&known.source) {
                sources.push(known.source);
            }
        }
        sources
    }

    /// Whether a password is needed first that opens those of another program.
    pub fn asks_primary(&self, cx: &App) -> bool {
        let sources = self.password_sources(cx);
        self.secrets != Secrets::Reading
            && sources.iter().any(|it| self.sealed_sources.contains(it))
    }

    /// Reads the saved passwords from the other programs and connects every
    /// chosen mailbox at once. Secrets are read only here, after this click.
    pub fn bring_over(&mut self, cx: &mut Context<Self>) {
        if self.secrets == Secrets::Reading {
            return;
        }
        let sources = self.password_sources(cx);
        if sources.is_empty() {
            self.secrets = Secrets::Done;
            return self.connect(cx);
        }
        self.secrets = Secrets::Reading;
        self.no_passwords.clear();
        let primary = SecretString::from(self.primary.read(cx).text());
        let reading = cx.background_spawn(async move {
            let service = ImportService::default();
            let sources = sources.into_iter();
            sources
                .map(|source| (source, service.secrets_of(source, &primary)))
                .collect()
        });
        cx.spawn(async move |list, cx| {
            let found = reading.await;
            list.update(cx, |list, cx| list.take_secrets(found, cx))
                .ok();
        })
        .detach();
        cx.notify();
    }

    /// Fills every mailbox whose password was read, then connects them. A
    /// program whose passwords could not be read is named so the user types
    /// those by hand; it never stops the rest. A mistyped primary password does,
    /// because it can be typed again.
    pub(super) fn take_secrets(&mut self, found: FromPrograms, cx: &mut Context<Self>) {
        for (source, result) in found {
            match result {
                Ok(secrets) => self.fill_from(source, &secrets, cx),
                Err(SecretReadError::PrimaryPassword)
                    if !self.primary.read(cx).text().is_empty() =>
                {
                    self.is_primary_wrong = true;
                }
                Err(_) => self.no_passwords.push(source),
            }
        }
        if self.is_primary_wrong {
            self.secrets = Secrets::NotTried;
            return cx.notify();
        }
        self.primary.update(cx, |field, cx| field.set_text("", cx));
        self.secrets = Secrets::Done;
        self.connect(cx);
    }

    /// Somebody may have typed a password already, or not want the mailbox.
    fn fill_from(&mut self, source: &'static str, secrets: &FoundSecrets, cx: &mut Context<Self>) {
        for known in &mut self.candidates {
            if known.source != source || !known.is_chosen || !known.is_empty(cx) {
                continue;
            }
            let Some(field) = known.password.clone() else {
                continue;
            };
            if let Some(passwords) = secrets.passwords_for(&known.account) {
                let text = passwords.receiving.expose_secret();
                field.update(cx, |field, cx| field.set_text(text, cx));
                known.account.sending_password = passwords.kind();
                known.brought = Some(passwords);
            }
        }
    }
}
