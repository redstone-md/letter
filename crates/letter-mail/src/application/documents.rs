use std::{io, sync::Arc};

use letter_core::Place;

use super::{off_thread::with_store, placer::Placer};
use crate::{
    domain::{
        document::{DocumentError, DocumentState, DocumentText, WaitingDocument},
        error::MailError,
        message::MessageId,
        placement::Origin,
    },
    infrastructure::{documents::DocumentReader, parsing::MimeParser, storage::MailStore},
};

/// Reads the text of attached documents in the background, for the search and
/// for the analysis.
pub struct Documents {
    store: Arc<MailStore>,
    placer: Placer,
    reader: Arc<DocumentReader>,
}

impl Documents {
    pub fn new(store: Arc<MailStore>, placer: Placer, reader: DocumentReader) -> Self {
        Self {
            store,
            placer,
            reader: Arc::new(reader),
        }
    }

    /// Reads up to `limit` documents, one after another, the newest first, and
    /// has their messages placed again. Returns those messages; none means
    /// that nothing is left whose source is here.
    ///
    /// Call it after a synchronisation and when nothing else is to do. A
    /// program that ends in the middle goes on with the same document.
    pub async fn read_waiting(
        &self,
        limit: usize,
    ) -> Result<Vec<(MessageId, Place)>, DocumentError> {
        let reader = self.reader.clone();
        let (changed, helper) = with_store(&self.store, move |store| {
            let mut changed = Vec::new();
            for document in store.waiting_documents(limit)? {
                let read = match read(store, &reader, document)? {
                    Ok(read) => read,
                    Err(error) => return Ok((changed, Err(error))),
                };
                for id in store.save_document(document, &read)? {
                    if !changed.contains(&id) {
                        changed.push(id);
                    }
                }
            }
            Ok((changed, Ok(())))
        })
        .await?;
        let placed = self.placer.place_all(changed, Origin::Again).await?;
        helper.map_err(DocumentError::Helper)?;
        Ok(placed)
    }
}

/// The inner error says that the helper could not be started.
fn read(
    store: &MailStore,
    reader: &DocumentReader,
    document: WaitingDocument,
) -> Result<io::Result<DocumentText>, MailError> {
    let source = store.kept_source(document.message)?.unwrap_or_default();
    let Some(file) = MimeParser.attached_file(&source, document.index) else {
        return Ok(Ok(DocumentText {
            state: DocumentState::Broken,
            text: String::new(),
        }));
    };
    let read = reader.read(&file.data);
    if let Ok(read) = &read
        && read.state.is_gap()
    {
        tracing::info!(id = document.message.0, state = ?read.state, "a document was not read");
    }
    Ok(read)
}
