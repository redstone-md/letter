//! A short reminder in the language of the conversation, from a fixed template.

use gpui::{AppContext as _, Context, Entity};
use letter_attention::{Language, ReturnItem, read_records};
use letter_mail::{MailStore, MessageId};
use rust_i18n::t;

use crate::session::Session;

/// Opens an answer to a question that nobody answered, with a reminder in it.
/// The user reads and sends it.
pub fn remind(session: &Entity<Session>, item: ReturnItem, cx: &mut gpui::App) {
    session.update(cx, |session, cx| prepare(session, item, cx));
}

fn prepare(session: &mut Session, item: ReturnItem, cx: &mut Context<Session>) {
    let Some(id) = session.message_of(&item) else {
        return session.inform(t!("bar.not_here"), cx);
    };
    session.open_message(id, cx);
    let store = session.services.store.clone();
    let reading = cx.background_spawn(async move { language(&store, id) });
    cx.spawn(async move |this, cx| {
        let text = t!("reminder.text", locale = reading.await).into_owned();
        this.update(cx, |session, cx| session.prepare_answer(id, text, cx))
            .ok();
    })
    .detach();
}

/// Blocks on the store. English is understood where the language of the mail is
/// unknown.
fn language(store: &MailStore, id: MessageId) -> &'static str {
    let records = store.facts(id).inspect_err(|error| {
        tracing::warn!(%error, "the language of a mail cannot be read");
    });
    let facts = read_records(&records.unwrap_or_default()).facts;
    match facts.and_then(|facts| facts.text.language) {
        Some(Language::Russian) => "ru",
        Some(Language::Ukrainian) => "uk",
        Some(Language::Czech) => "cs",
        _ => "en",
    }
}
