/// Mail that is judged, for the first time or again.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Judging {
    pub left: usize,
    /// The most that was left since the last time there was nothing.
    pub total: usize,
}

impl Judging {
    pub fn is_going_on(self) -> bool {
        self.left > 0
    }

    /// What the caretaker counted. It may be more than before, because judging
    /// one mail touches others.
    pub(crate) fn tell(&mut self, left: usize) {
        *self = Self {
            left,
            total: if left == 0 { 0 } else { self.total.max(left) },
        };
    }
}
