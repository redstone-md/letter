//! Pieces of words and their numbers, read where they stand in the program.

/// The digest of a piece as far as it was read. It grows sign by sign, so that
/// all beginnings of a word cost one pass (FNV-1a).
#[derive(Clone, Copy)]
pub struct Prefix(u32);

impl Default for Prefix {
    fn default() -> Self {
        Self(0x811c_9dc5)
    }
}

impl Prefix {
    pub fn push(&mut self, sign: char) {
        let mut bytes = [0; 4];
        for byte in sign.encode_utf8(&mut bytes).bytes() {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
}

/// The numbers of one piece, one byte each.
pub type Row<'t> = &'t [u8];

/// Sorted digests, then the rows in the same order.
pub struct Table {
    digests: &'static [[u8; 4]],
    rows: &'static [u8],
    columns: usize,
}

impl Table {
    pub fn read(bytes: &'static [u8], columns: usize) -> Option<Self> {
        let count = bytes.len() / (4 + columns);
        if count == 0 || count * (4 + columns) != bytes.len() {
            return None;
        }
        let (digests, rows) = bytes.split_at(count * 4);
        let (digests, _) = digests.as_chunks();
        Some(Self {
            digests,
            rows,
            columns,
        })
    }

    pub fn row(&self, piece: Prefix) -> Option<Row<'_>> {
        let digest = |bytes: &[u8; 4]| u32::from_le_bytes(*bytes);
        let at = self.digests.binary_search_by_key(&piece.0, digest).ok()?;
        self.rows.get(at * self.columns..(at + 1) * self.columns)
    }

    /// The numbers of a sign that stands for many, such as `<num>`.
    pub fn sign(&self, name: &str) -> Option<Row<'_>> {
        let mut prefix = Prefix::default();
        name.chars().for_each(|sign| prefix.push(sign));
        self.row(prefix)
    }
}
