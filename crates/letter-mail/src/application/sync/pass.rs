use super::ingest::LocalFolder;

/// What a pass found.
#[derive(Debug)]
pub(crate) struct Pass {
    pub folder: LocalFolder,
    /// Messages in the window that the store lacks although they are old.
    /// History reads them; they are no news.
    pub older: Vec<u32>,
    /// It gave way before the end. The next pass finds the rest new again.
    pub is_broken_off: bool,
}
