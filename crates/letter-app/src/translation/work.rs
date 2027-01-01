//! Orders words and takes them in as they come.

use gpui::Context;
use letter_mail::MessageId;
use letter_translate::{Order, Paragraph, TranslationError};
use tokio::sync::mpsc::unbounded_channel;

use super::{
    state::{MailTranslation, Phase, Translations, Work},
    words::missing_in_chat,
};
use crate::{restoring::Restorations, session::Session};

impl Session {
    /// Wants paragraphs of a mail translated. What is known or on its way
    /// already costs nothing, so the views may ask whenever they like.
    pub fn want_words(
        &mut self,
        id: MessageId,
        paragraphs: impl IntoIterator<Item = Paragraph>,
        cx: &mut Context<Self>,
    ) {
        // Below a letter stands who wrote it, and a name has no translation.
        let sender = self.open_messages().iter().find(|it| it.id == id);
        let name = sender.map_or(String::new(), |it| it.from.display_name().to_owned());
        let translations = self.area_mut::<Translations>();
        let Some(pair) = translations.shown(id).and_then(MailTranslation::pair) else {
            return;
        };
        let Some(mail) = translations.mails.get_mut(&id) else {
            return;
        };
        let had_rest = mail.rest.is_some();
        for paragraph in paragraphs {
            if paragraph.text.trim() != name {
                mail.ask(paragraph);
            }
        }
        if had_rest != mail.rest.is_some() {
            cx.notify();
        }
        let mut waiting = std::mem::take(&mut mail.waiting);
        waiting.retain(|paragraph| !translations.has_words(&pair, paragraph));
        if let Some(mail) = translations.mails.get_mut(&id) {
            mail.waiting = waiting;
        }
        self.translate_waiting(id, cx);
    }

    /// Wants the words of the open chat that somebody asked to translate.
    pub fn translate_chat(&mut self, cx: &mut Context<Self>) {
        self.look_for_lost_letters(cx);
        self.hear_languages(cx);
        let Some(translations) = self.area::<Translations>() else {
            return;
        };
        let messages = self.open_messages().iter();
        let messages = messages.filter(|it| translations.shown(it.id).is_some());
        let wanted: Vec<_> = messages
            .map(|message| (message.id, missing_in_chat(translations, message)))
            .collect();
        for (id, missing) in wanted {
            self.want_words(id, missing, cx);
        }
    }

    /// One helper for each mail at a time.
    fn translate_waiting(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let Some(service) = self.services.translation.clone() else {
            return;
        };
        let restorations = self.area::<Restorations>();
        if restorations.is_some_and(|all| all.is_looking(id)) {
            // The views ask again when more is known.
            return;
        }
        let runtime = self.services.runtime.handle().clone();
        let Some(mail) = self.area_mut::<Translations>().mails.get_mut(&id) else {
            return;
        };
        let Some(pair) = mail.pair().filter(|_| mail.work.is_none()) else {
            return;
        };
        let paragraphs = std::mem::take(&mut mail.waiting);
        if paragraphs.is_empty() {
            return;
        }
        let order = Order {
            pair: pair.clone(),
            paragraphs: self.with_whole_words(id, &paragraphs),
        };
        let (sink, mut words) = unbounded_channel();
        let (tell, told) = futures::channel::oneshot::channel();
        let worker = runtime.spawn(async move {
            let result = service.translator.translate(order, sink).await;
            // Nobody listens when the mail was given up.
            let _closed = tell.send(result);
        });
        let listening = cx.spawn(async move |this, cx| {
            while let Some(first) = words.recv().await {
                let mut arrived = vec![first];
                while let Ok(next) = words.try_recv() {
                    arrived.push(next);
                }
                let is_there = this.update(cx, |session, cx| {
                    for words in arrived {
                        if let Some(paragraph) = paragraphs.get(words.index) {
                            let words = match session.area::<Restorations>() {
                                Some(all) => all.from_translator(id, &paragraph.text, words),
                                None => words,
                            };
                            let translations = session.area_mut::<Translations>();
                            translations.keep(&pair, paragraph.clone(), words);
                        }
                    }
                    cx.notify();
                });
                if is_there.is_err() {
                    return;
                }
            }
            let result = told.await.unwrap_or(Err(TranslationError::Ended));
            this.update(cx, |session, cx| session.end_work(id, result, cx))
                .ok();
        });
        if let Some(mail) = self.area_mut::<Translations>().mails.get_mut(&id) {
            mail.work = Some(Work {
                worker,
                _listening: listening,
            });
        }
        cx.notify();
    }

    /// A translator cannot do anything with half a word.
    fn with_whole_words(&self, id: MessageId, paragraphs: &[Paragraph]) -> Vec<Paragraph> {
        let restorations = self.area::<Restorations>();
        let whole = |paragraph: &Paragraph| {
            let mended = restorations?.for_translator(id, &paragraph.text)?;
            Some(Paragraph {
                links: paragraph.links.iter().map(|it| mended.range(it)).collect(),
                text: mended.text,
            })
        };
        let paragraphs = paragraphs.iter();
        paragraphs
            .map(|paragraph| whole(paragraph).unwrap_or_else(|| paragraph.clone()))
            .collect()
    }

    fn end_work(
        &mut self,
        id: MessageId,
        result: Result<(), TranslationError>,
        cx: &mut Context<Self>,
    ) {
        let translations = self.area_mut::<Translations>();
        translations.revision += 1;
        if let Some(mail) = translations.mails.get_mut(&id) {
            mail.work = None;
            match result {
                Ok(()) => {}
                // Somebody removed the language meanwhile.
                Err(TranslationError::Missing) => return self.look_for_way(id, cx),
                Err(error) => {
                    tracing::warn!(%error, "a mail stays in its language");
                    mail.start_over();
                    mail.phase = Phase::Failed;
                }
            }
        }
        cx.notify();
        self.translate_waiting(id, cx);
    }

    /// "Translate the rest".
    pub fn translate_rest(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let translations = self.area_mut::<Translations>();
        translations.revision += 1;
        if let Some(mail) = translations.mails.get_mut(&id) {
            mail.allow_rest();
        }
        cx.notify();
    }
}
