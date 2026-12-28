//! Letters on the pages of accounts. They may belong to a password whose field
//! lost the focus, so they neither act nor appear anywhere. Only G and the
//! letter of a place go through, or the page could not be left by keyboard.

use std::time::Instant;

use super::key_guard::BURST;

/// G by its Latin name, and as a Cyrillic layout may name the same key.
const GO: [&str; 2] = ["g", "п"];

#[derive(Default)]
pub struct StrayKeys {
    /// When the last letter came that others may follow.
    last: Option<Instant>,
}

impl StrayKeys {
    /// True when the letter must not act. `is_after_go` tells that G waits for
    /// its second letter.
    pub fn stops(&mut self, key: &str, is_after_go: bool, at: Instant) -> bool {
        if self.goes_on(at) {
            return true;
        }
        let is_go = !is_after_go && GO.contains(&key);
        if !is_go {
            self.last = Some(at);
        }
        !is_go && !is_after_go
    }

    /// Whether the letter still belongs to what was typed on such a page: a
    /// password with "gn" in it must not decide about mail on the next one.
    pub fn goes_on(&mut self, at: Instant) -> bool {
        let is_near = self
            .last
            .is_some_and(|last| at.duration_since(last) <= BURST);
        self.last = is_near.then_some(at);
        is_near
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_password_beside_its_field_acts_nowhere() {
        let mut keys = StrayKeys::default();
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        assert!(keys.stops("x", false, at(0)));
        assert!(keys.stops("g", false, at(90)));
        assert!(keys.stops("n", false, at(180)));
        // It begins with the way to Now; its rest reaches nothing there.
        assert!(!keys.stops("g", false, at(2000)));
        assert!(!keys.stops("n", true, at(2090)));
        assert!(keys.goes_on(at(2180)));
        assert!(keys.goes_on(at(2270)));
        assert!(!keys.goes_on(at(3000)));
    }
}
