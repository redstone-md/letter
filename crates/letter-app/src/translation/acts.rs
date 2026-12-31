//! What a user can ask for: a translation, another language, no more offers.

use std::sync::Arc;

use futures::{FutureExt, channel::oneshot};
use gpui::{AppContext, Context};
use letter_attention::WordRules;
use letter_mail::{Message, MessageId};
use letter_translate::{LanguagePair, ModelStore};
use rust_i18n::t;

use super::{
    languages,
    state::{Choice, MailTranslation, Phase, Translations},
};
use crate::session::Session;

/// Mail of one chat whose language is looked for; older ones are rarely read.
const MOST_HEARD: usize = 40;

impl Session {
    /// Finds out in which languages the open mail is written, once for each.
    pub fn hear_languages(&mut self, cx: &mut Context<Self>) {
        if self.services.translation.is_none() {
            return;
        }
        let foreign = self.open_messages().iter().rev().take(MOST_HEARD);
        let foreign = foreign.filter(|it| !it.outgoing && it.has_text_here());
        let mut new: Vec<_> = foreign.map(|message| message.id).collect();
        let known = &mut self.area_mut::<Translations>().languages;
        new.retain(|id| !known.contains_key(id));
        if new.is_empty() {
            return;
        }
        known.extend(new.iter().map(|id| (*id, None)));
        let store = self.services.store.clone();
        let hearing = cx.background_spawn(async move {
            let rules = WordRules::new();
            let heard = new.into_iter();
            heard
                .map(|id| (id, languages::hear(&store, &rules, id)))
                .collect::<Vec<_>>()
        });
        // Nobody hears a mail twice, so this goes on when another mail is opened.
        let (over, waiting) = oneshot::channel();
        cx.spawn(async move |this, cx| {
            let heard = hearing.await;
            this.update(cx, |session, cx| {
                let translations = session.area_mut::<Translations>();
                for (id, language) in heard {
                    // The user may have said it meanwhile.
                    let known = translations.languages.entry(id).or_default();
                    *known = known.take().or(language);
                }
                translations.revision += 1;
                cx.notify();
            })
            .ok();
            over.send(()).ok();
        })
        .detach();
        self.area_mut::<Translations>().hearing = Some(waiting.shared());
    }

    /// The language of a mail that a translation should be offered for.
    pub fn offered_language(&self, message: &Message) -> Option<&str> {
        let service = self.services.translation.as_ref()?;
        let translations = self.area::<Translations>()?;
        let language = translations.languages.get(&message.id)?.as_deref()?;
        let to = languages::target(&self.settings.reading);
        let is_possible = service
            .catalogue
            .route(&LanguagePair::new(language, to))
            .is_some();
        let is_wanted = languages::wants_offer(&self.settings.reading, language);
        (is_possible && is_wanted && !message.outgoing).then_some(language)
    }

    /// Between the words of the sender and the translation.
    pub fn toggle_translation(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let translations = self.area_mut::<Translations>();
        translations.revision += 1;
        if let Some(mail) = translations.mails.get_mut(&id) {
            mail.is_shown = !mail.is_shown;
            mail.choice = None;
            if !mail.is_shown && mail.work.is_some() {
                // What has come is kept, the rest is not wanted now.
                mail.start_over();
            }
            if !mail.is_shown && !matches!(mail.phase, Phase::Open) {
                // An offer that was turned down is an offer again.
                translations.mails.remove(&id);
                self.stop_language_download(id);
            }
            return cx.notify();
        }
        let to = languages::target(&self.settings.reading);
        self.begin_translation(id, None, to, cx);
    }

    /// Translates into or from another language than Letter would take.
    pub fn choose_translation(
        &mut self,
        (id, choice): (MessageId, Choice),
        language: &str,
        cx: &mut Context<Self>,
    ) {
        let usual = languages::target(&self.settings.reading);
        // It would bring the language that was not meant.
        self.stop_language_download(id);
        let translations = self.area_mut::<Translations>();
        if choice == Choice::From {
            translations.languages.insert(id, Some(language.to_owned()));
        }
        let known = translations.mails.remove(&id);
        let (from, to) = known.map_or((None, usual), |mail| (mail.from.clone(), mail.to.clone()));
        let (from, to) = match choice {
            Choice::From => (Some(language.to_owned()), to),
            Choice::To => (from, language.to_owned()),
        };
        self.begin_translation(id, from, to, cx);
    }

    pub fn ask_translation_language(
        &mut self,
        id: MessageId,
        choice: Choice,
        cx: &mut Context<Self>,
    ) {
        if let Some(mail) = self.area_mut::<Translations>().mails.get_mut(&id) {
            mail.choice = (mail.choice != Some(choice)).then_some(choice);
        }
        cx.notify();
    }

    fn begin_translation(
        &mut self,
        id: MessageId,
        from: Option<String>,
        to: String,
        cx: &mut Context<Self>,
    ) {
        let translations = self.area_mut::<Translations>();
        let known = translations.languages.get(&id).cloned().flatten();
        let mail = MailTranslation::new(from.or(known), to);
        let is_known = mail.from.is_some();
        translations.mails.insert(id, mail);
        cx.notify();
        if is_known {
            return self.look_for_way(id, cx);
        }
        let store = self.services.store.clone();
        let hearing =
            cx.background_spawn(async move { languages::hear(&store, &WordRules::new(), id) });
        cx.spawn(async move |this, cx| {
            let heard = hearing.await;
            this.update(cx, |session, cx| {
                let translations = session.area_mut::<Translations>();
                if let Some(mail) = translations.mails.get_mut(&id) {
                    if heard.is_none() {
                        (mail.phase, mail.choice) = (Phase::Unknown, Some(Choice::From));
                    }
                    mail.from = heard;
                    session.look_for_way(id, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Opens the way for the words, or says what is missing.
    pub(super) fn look_for_way(&mut self, id: MessageId, cx: &mut Context<Self>) {
        cx.notify();
        let Some(service) = self.services.translation.clone() else {
            return;
        };
        let translations = self.area_mut::<Translations>();
        translations.revision += 1;
        let Some(mail) = translations.mails.get_mut(&id) else {
            return;
        };
        let Some(pair) = mail.pair() else {
            return;
        };
        mail.start_over();
        mail.phase = match service.catalogue.route(&pair) {
            None => Phase::NoWay,
            Some(route) => {
                let missing = route.iter().filter(|model| !service.models.has(model));
                match missing.map(|model| model.download()).sum() {
                    0 => Phase::Open,
                    bytes => Phase::Missing(bytes),
                }
            }
        };
    }

    pub fn never_offer_translation(&mut self, language: &str, cx: &mut Context<Self>) {
        let language = language.to_owned();
        let name = languages::name_in("from", &language);
        self.change_settings(cx, |settings| {
            if !settings.reading.never_offer.contains(&language) {
                settings.reading.never_offer.push(language);
            }
        });
        self.inform(t!("translation.never_done", language = name), cx);
    }

    /// Takes a language from the disk. Mail that is translated stays so until
    /// it is closed.
    pub fn remove_language(&mut self, language: &str, cx: &mut Context<Self>) {
        let Some(service) = self.services.translation.clone() else {
            return;
        };
        let models = service.catalogue.models.iter();
        let models: Vec<_> = models
            .filter(|model| model.from == language || model.to == language)
            .cloned()
            .collect();
        let store: Arc<dyn ModelStore> = service.models.clone();
        let removal = async move {
            let removed = tokio::task::spawn_blocking(move || {
                models.iter().try_for_each(|model| store.remove(model))
            });
            Ok(removed.await??)
        };
        self.run(removal, cx, |session, _, _| {
            session.area_mut::<Translations>().revision += 1;
        });
    }
}
