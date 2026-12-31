//! Translates mail on this computer.
//!
//! [`Translator`] is the way a translation is made and can be exchanged;
//! [`LocalTranslator`] is the one of Letter. It gives masked sentences to a
//! process of its own and believes nothing that comes back: figures, links and
//! account numbers must be those of the original, else the sentence stays as it
//! was written.
//!
//! The languages lie in files that [`Models`] downloads once, checked against
//! the sums in [`Catalogue`].

mod application;
mod domain;
mod infrastructure;

pub use application::{
    paragraph::translate_paragraph,
    ports::{Engine, ModelStore, Progress, Sentence, Translator},
};
pub use domain::{
    catalogue::{Catalogue, LanguagePair, Model, ModelFile, Route},
    error::{ModelError, TranslationError},
    order::{Order, Paragraph, Translated},
    plain::PlainText,
};
pub use infrastructure::{local::LocalTranslator, models::Models, process::Program};
