/// How rows are drawn; the same for the whole list.
#[derive(Debug, Clone, Copy)]
pub struct RowStyle {
    /// One line across the window instead of two beside a mail.
    pub is_wide: bool,
    pub is_compact: bool,
    /// Marks the account, for lists that mix several.
    pub shows_account: bool,
    /// The day stands above, so a row needs only the time.
    pub is_under_day: bool,
    /// The window is narrow: the preview goes before anything else.
    pub is_cramped: bool,
}

impl RowStyle {
    /// In units of the text size, see `dp`.
    pub fn height(self) -> f32 {
        match (self.is_wide, self.is_compact) {
            (true, true) => 36.,
            (true, false) => 44.,
            (false, true) => 56.,
            (false, false) => 72.,
        }
    }
}
