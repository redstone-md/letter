use std::{ops::Range, sync::Arc};

use async_trait::async_trait;
use tokio::sync::mpsc::UnboundedSender;

use crate::domain::{
    catalogue::Model,
    error::{ModelError, TranslationError},
    order::{Order, Translated},
};

/// One way to translate. Dropping the future stops the work.
#[async_trait]
pub trait Translator: Send + Sync {
    /// Sends the paragraphs one by one and in order, so that the first lines
    /// show at once.
    async fn translate(
        &self,
        order: Order,
        sink: UnboundedSender<Translated>,
    ) -> Result<(), TranslationError>;
}

/// Hears how many bytes of a download have come.
pub type Progress = Arc<dyn Fn(u64) + Send + Sync>;

/// The languages on this computer.
#[async_trait]
pub trait ModelStore: Send + Sync {
    /// Looks at the disk.
    fn has(&self, model: &Model) -> bool;
    /// Dropping the future stops the download and leaves nothing behind.
    async fn fetch(&self, model: &Model, progress: Progress) -> Result<(), ModelError>;
    /// Also takes away older versions of the same direction.
    fn remove(&self, model: &Model) -> Result<(), ModelError>;
}

/// A sentence in the other language, with the places of the ranges that were
/// asked for.
pub struct Sentence {
    pub text: String,
    pub ranges: Vec<Option<Range<usize>>>,
}

/// What translates one sentence with marks in it. It may be wrong.
#[async_trait]
pub trait Engine: Send {
    async fn sentence(
        &mut self,
        text: &str,
        ranges: &[Range<usize>],
    ) -> Result<Sentence, TranslationError>;
}
