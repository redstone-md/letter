//! Translations that were made beforehand, because the demo has no languages
//! and never goes online. The words are those of the real translator.

use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use letter_translate::{
    Catalogue, LanguagePair, Model, ModelError, ModelStore, Order, Progress, Translated,
    TranslationError, Translator,
};
use serde::Deserialize;
use tokio::sync::mpsc::UnboundedSender;

use crate::translation::Translation;

const WORDS: &str = include_str!("translation.json");
/// Languages with prepared mail, and those it was translated into.
const FROM: [&str; 3] = ["cs", "de", "uk"];
const TO: [&str; 2] = ["en", "ru"];
/// So that the line above the mail can be seen at work.
const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 120 });
const STEPS: u64 = 20;

/// The words of links stand between `[` and `]`.
#[derive(Deserialize)]
struct Prepared {
    text: String,
    en: String,
    ru: String,
}

struct PreparedTranslator(HashMap<String, Prepared>);

/// Downloads that only count.
#[derive(Default)]
struct PretendedModels(Mutex<Vec<LanguagePair>>);

pub fn translation() -> Translation {
    let mut catalogue = Catalogue::built_in();
    catalogue.models.retain(|model| {
        let is_first = FROM.contains(&model.from.as_str()) && model.to == "en";
        is_first || (model.from == "en" && TO.contains(&model.to.as_str()))
    });
    let words: Vec<Prepared> = serde_json::from_str(WORDS).unwrap_or_else(|error| {
        tracing::error!(%error, "the demo has no translations");
        Vec::new()
    });
    let words = words.into_iter().map(|words| (words.text.clone(), words));
    Translation {
        catalogue: Arc::new(catalogue),
        models: Arc::new(PretendedModels::default()),
        translator: Arc::new(PreparedTranslator(words.collect())),
    }
}

/// Takes the marks out and says where they stood.
fn links_in(marked: &str) -> (String, Vec<Option<Range<usize>>>) {
    let mut text = String::new();
    let mut links = Vec::new();
    for part in marked.split('[') {
        match part.split_once(']') {
            Some((words, rest)) => {
                let start = text.len();
                text.push_str(words);
                links.push(Some(start..text.len()));
                text.push_str(rest);
            }
            None => text.push_str(part),
        }
    }
    (text, links)
}

#[async_trait]
impl Translator for PreparedTranslator {
    async fn translate(
        &self,
        order: Order,
        sink: UnboundedSender<Translated>,
    ) -> Result<(), TranslationError> {
        for (index, paragraph) in order.paragraphs.into_iter().enumerate() {
            tokio::time::sleep(PAUSE).await;
            let prepared = self.0.get(&paragraph.text);
            let prepared = prepared.map(|words| match order.pair.to.as_str() {
                "ru" => links_in(&words.ru),
                _ => links_in(&words.en),
            });
            let is_known = prepared.is_some();
            let (text, mut links) = prepared.unwrap_or_else(|| {
                let links = paragraph.links.iter().cloned().map(Some);
                (paragraph.text, links.collect())
            });
            links.resize(paragraph.links.len(), None);
            let translated = Translated {
                index,
                text,
                links,
                kept: usize::from(!is_known),
            };
            if sink.send(translated).is_err() {
                break;
            }
        }
        Ok(())
    }
}

#[async_trait]
impl ModelStore for PretendedModels {
    fn has(&self, model: &Model) -> bool {
        let here = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        here.contains(&model.pair())
    }

    async fn fetch(&self, model: &Model, progress: Progress) -> Result<(), ModelError> {
        for step in 1..=STEPS {
            tokio::time::sleep(PAUSE).await;
            progress(model.download() * step / STEPS);
        }
        let mut here = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        here.push(model.pair());
        Ok(())
    }

    fn remove(&self, model: &Model) -> Result<(), ModelError> {
        let mut here = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        here.retain(|pair| *pair != model.pair());
        Ok(())
    }
}
