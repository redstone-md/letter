//! Letters of a password beside its field.

use std::time::Instant;

use super::KeyGuard;

impl<S: Clone> KeyGuard<S> {
    /// A letter that may belong to a password must not act, and is held until
    /// it comes up. True when it is one.
    pub fn is_stray(
        &mut self,
        key: &str,
        is_on_accounts: bool,
        is_after_go: bool,
        at: Instant,
    ) -> bool {
        let is_stopped = if is_on_accounts {
            self.typed = None;
            self.forget_letters();
            self.stray.stops(key, is_after_go, at)
        } else {
            self.stray.goes_on(at)
        };
        if is_stopped {
            self.held = Some(key.to_owned());
            self.is_held_in_field = false;
        }
        is_stopped
    }
}
