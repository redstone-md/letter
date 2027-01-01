//! Mail in the language of its reader. The words of the sender stay what
//! everything else works with: cases, spam, codes, search, answers.

mod acts;
mod download;
mod languages;
mod line;
mod section;
mod service;
mod state;
#[cfg(test)]
mod tests;
mod words;
mod work;

use gpui::{AnyView, App, Context, Div, Entity, actions, prelude::*};
use letter_mail::MessageId;

pub use languages::hear;
pub use line::{kept_line, translation_line};
pub use service::{Translation, is_helper};
pub use state::Translations;
pub use words::{TranslatedText, text_in};

use self::section::TranslationSection;
use crate::{
    areas::{Area, bind_letters},
    command::{Command, commands},
    session::Session,
    settings::Category,
    workspace::Workspace,
};

actions!(translation, [TranslateMail]);

pub struct TranslationArea;

impl Area for TranslationArea {
    fn bind_keys(&self, cx: &mut App) {
        bind_letters([("t", Box::new(TranslateMail))], cx);
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        Workspace::on::<TranslateMail>(root, Session::translate_current, cx)
    }

    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<(Category, AnyView)> {
        session.read(cx).services.translation.as_ref()?;
        let section = cx.new(|cx| TranslationSection::new(session.clone(), cx));
        Some((Category::Reading, section.into()))
    }

    fn commands(&self) -> &'static [Command] {
        static TRANSLATE: [Command; 1] = commands! {
            Decide: "translation.command", "translate", Languages, TranslateMail, on_readable_mail;
        };
        &TRANSLATE
    }
}

fn on_readable_mail(session: &Session) -> Option<&'static str> {
    session
        .mail_to_translate()
        .is_none()
        .then_some("command.needs.open_mail")
}

impl Session {
    /// The open mail, and in a chat the last one of the others.
    fn mail_to_translate(&self) -> Option<MessageId> {
        self.services.translation.as_ref()?;
        if !self.page.is_ground() {
            return None;
        }
        if self.is_messenger() {
            let mut messages = self.open_messages().iter();
            return messages.rfind(|message| !message.outgoing).map(|it| it.id);
        }
        let mail = &self.mail;
        let is_here = mail.is_reading && mail.arriving.is_none();
        mail.selected.filter(|_| is_here)
    }

    pub fn translate_current(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.mail_to_translate() {
            self.toggle_translation(id, cx);
        }
    }
}
