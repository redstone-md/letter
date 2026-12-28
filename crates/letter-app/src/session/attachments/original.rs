//! The message as it came, byte by byte: for mail that Letter cannot show, and
//! for mail that the server gave away.

use gpui::Context;
use letter_accounts::Account;
use letter_attention::KeptCopies;
use letter_core::AppPaths;
use letter_mail::Message;
use rust_i18n::t;

use super::{Session, files};
use crate::app::services::Services;

/// Longer names are cut; some systems refuse them.
const LONGEST_NAME: usize = 80;

impl Session {
    /// Saves the source of a message to the downloads folder.
    pub fn save_original(&mut self, message: &Message, cx: &mut Context<Self>) {
        let name = original_name(&message.subject);
        let work = self.original(message, |raw| async move {
            let write = move || files::write_new(&AppPaths::downloads_dir(), &name, &raw);
            Ok(tokio::task::spawn_blocking(write).await??)
        });
        if let Some(work) = work {
            self.run(work, cx, |session, path, cx| {
                if let Some(path) = path {
                    session.report_saved(&path, cx);
                }
            });
        }
    }

    /// Puts a message that the server lost back into its inbox.
    pub fn restore_to_inbox(&mut self, message: &Message, cx: &mut Context<Self>) {
        let gateway = self.services.gateway.clone();
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let work = self.original(message, |raw| async move {
            Ok(gateway.restore_to_inbox(&account, &raw).await?)
        });
        let id = message.id;
        if let Some(work) = work
            && self.mail.restored.insert(id)
        {
            cx.notify();
            self.run(work, cx, move |session, done, cx| {
                if done.is_some() {
                    session.inform(t!("moved.inbox"), cx);
                    session.synchronize(cx);
                } else {
                    session.mail.restored.remove(&id);
                }
            });
        }
    }

    /// Does something with the source: the copy that was kept, or what the
    /// server has.
    fn original<A, T, F>(
        &self,
        message: &Message,
        act: A,
    ) -> Option<impl Future<Output = anyhow::Result<T>> + Send + use<A, T, F>>
    where
        A: FnOnce(Vec<u8>) -> F + Send + 'static,
        T: Send + 'static,
        F: Future<Output = anyhow::Result<T>> + Send,
    {
        let account = self.account(&message.account).cloned()?;
        let (services, message) = (self.services.clone(), message.clone());
        Some(async move { act(source(&services, &account, message).await?).await })
    }
}

async fn source(
    services: &Services,
    account: &Account,
    message: Message,
) -> anyhow::Result<Vec<u8>> {
    let (work, key) = (services.work.clone(), message.key);
    let kept = tokio::task::spawn_blocking(move || work.copy(&key)).await??;
    match kept.filter(|copy| copy.is_complete) {
        Some(copy) => Ok(copy.source),
        None => Ok(services.gateway.source(account, message.id).await?),
    }
}

/// The subject as the name of a file.
fn original_name(subject: &str) -> String {
    let mut name: String = subject
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .take(LONGEST_NAME)
        .collect();
    name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(|letter: char| letter == '.' || letter.is_whitespace());
    format!("{}.eml", if name.is_empty() { "message" } else { name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subject_cannot_leave_the_folder() {
        assert_eq!(original_name("../../etc/passwd"), "etc passwd.eml");
        assert_eq!(original_name("C:\\a?\n"), "C a.eml");
        assert_eq!(original_name(" .. "), "message.eml");
    }
}
