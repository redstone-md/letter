use std::{path::PathBuf, sync::Arc};

use async_trait::async_trait;
use tokio::sync::{Mutex, mpsc::UnboundedSender};

use super::{
    models::Models,
    process::{Program, Running},
};
use crate::{
    application::{
        paragraph::translate_paragraph,
        ports::{ModelStore, Translator},
    },
    domain::{
        catalogue::{Catalogue, LanguagePair},
        error::TranslationError,
        order::{Order, Translated},
    },
};

/// Translates with the models on this computer, in a process of its own. That
/// process stays for the next mail in the same language and ends after a
/// minute without one, so that no memory is taken when nothing is translated.
pub struct LocalTranslator {
    program: Program,
    catalogue: Arc<Catalogue>,
    models: Arc<Models>,
    idle: Mutex<Option<(LanguagePair, Running)>>,
}

impl LocalTranslator {
    pub fn new(program: Program, catalogue: Arc<Catalogue>, models: Arc<Models>) -> Self {
        Self {
            program,
            catalogue,
            models,
            idle: Mutex::default(),
        }
    }

    fn folders(&self, pair: &LanguagePair) -> Result<Vec<PathBuf>, TranslationError> {
        let route = self.catalogue.route(pair);
        let route = route.ok_or_else(|| TranslationError::NoRoute {
            from: pair.from.clone(),
            to: pair.to.clone(),
        })?;
        if !route.iter().all(|model| self.models.has(model)) {
            return Err(TranslationError::Missing);
        }
        Ok(route.iter().map(|model| self.models.path(model)).collect())
    }

    async fn helper(&self, pair: &LanguagePair) -> Result<Running, TranslationError> {
        let folders = self.folders(pair)?;
        if let Some((of, mut running)) = self.idle.lock().await.take()
            && of == *pair
            && running.is_alive()
        {
            return Ok(running);
        }
        Running::start(&self.program, &folders).await
    }
}

#[async_trait]
impl Translator for LocalTranslator {
    async fn translate(
        &self,
        order: Order,
        sink: UnboundedSender<Translated>,
    ) -> Result<(), TranslationError> {
        // It is dropped, and with it the process, when this stops half way.
        let mut helper = self.helper(&order.pair).await?;
        for (index, paragraph) in order.paragraphs.iter().enumerate() {
            let translated =
                translate_paragraph(&mut helper, &order.pair, index, paragraph).await?;
            if sink.send(translated).is_err() {
                return Ok(());
            }
        }
        *self.idle.lock().await = Some((order.pair, helper));
        Ok(())
    }
}
