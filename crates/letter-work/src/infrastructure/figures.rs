//! The numbers of a mail as bytes. As JSON they would be three times as large.

use letter_attention::Figure;

const PLACE: usize = size_of::<u32>();
const ENTRY: usize = PLACE + size_of::<i64>();

/// Nothing for a mail without numbers, so that nobody has to read it.
pub(super) fn write(figures: &[Figure]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(figures.len() * ENTRY);
    for figure in figures {
        bytes.extend(figure.place.to_le_bytes());
        bytes.extend(figure.value.to_le_bytes());
    }
    (!bytes.is_empty()).then_some(bytes)
}

pub(super) fn read(bytes: &[u8]) -> Vec<Figure> {
    let (entries, _) = bytes.as_chunks::<ENTRY>();
    let figures = entries.iter().filter_map(|entry| {
        let (place, value) = entry.split_first_chunk::<PLACE>()?;
        Some(Figure {
            place: u32::from_le_bytes(*place),
            value: i64::from_le_bytes(value.try_into().ok()?),
        })
    });
    figures.collect()
}
