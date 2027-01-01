//! Days that are named without a demand.

use super::{Clock, Reader, Times, accept::Context};
use crate::domain::demand::{Hits, Span};

impl Times {
    /// Named days that lie ahead, whatever they are for. Those of a sale, a
    /// parcel or a promise of the sender are left out, and so is "Friday".
    pub fn days_ahead(&self, hits: &Hits<'_>, clock: &Clock) -> Vec<Span> {
        let reader = Reader::new(hits, clock, &self.marks);
        let context = Context::new(hits);
        let days = self.all.iter().filter(|(_, meaning, words)| {
            reader.is_ahead(*meaning) && !context.is_harmless(*words)
        });
        days.map(|(_, _, words)| *words).collect()
    }
}
