//! The ways back of what was done, the last one last.

use std::collections::VecDeque;

/// Actions that can be taken back one after another (section 11).
const STEPS: usize = 100;

pub struct Trail<T> {
    steps: VecDeque<T>,
    /// How many were kept, without those that `drop_since` took.
    kept: usize,
    /// The steps of one action that is still being carried out. They may be
    /// more than the trail holds, and none of them may fall off its end.
    open: Option<Vec<T>>,
}

impl<T> Default for Trail<T> {
    fn default() -> Self {
        Self {
            steps: VecDeque::new(),
            kept: 0,
            open: None,
        }
    }
}

impl<T> Trail<T> {
    pub fn keep(&mut self, step: T) {
        if let Some(open) = &mut self.open {
            return open.push(step);
        }
        self.kept += 1;
        if self.steps.len() == STEPS {
            self.steps.pop_front();
        }
        self.steps.push_back(step);
    }

    /// What is kept from now on belongs to one action.
    pub fn begin(&mut self) {
        self.open = Some(Vec::new());
    }

    /// Everything since `begin`, for one step that takes all of it back.
    pub fn end(&mut self) -> Vec<T> {
        self.open.take().unwrap_or_default()
    }

    pub fn pop(&mut self) -> Option<T> {
        self.steps.pop_back()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn kept(&self) -> usize {
        self.kept
    }

    /// Takes the steps after the first `count` off, the last one first. Never
    /// more, also when nothing is left of some of them.
    pub fn drop_since(&mut self, count: usize) -> Vec<T> {
        let steps = (count..self.kept).map_while(|_| self.steps.pop_back());
        let steps = steps.collect();
        // Asked for the same moment again, it finds nothing.
        self.kept = count;
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_action_of_many_steps_loses_none_and_pushes_out_one() {
        let mut trail = Trail::default();
        (0..STEPS).for_each(|_| trail.keep(vec![0]));
        trail.begin();
        (1..=200).for_each(|step| trail.keep(vec![step]));
        let joined: Vec<_> = trail.end().into_iter().flatten().collect();
        assert_eq!(joined, (1..=200).collect::<Vec<_>>());
        trail.keep(joined);
        assert_eq!(trail.kept(), STEPS + 1);
        assert_eq!(trail.pop().map(|steps| steps.len()), Some(200));
        assert_eq!(std::iter::from_fn(|| trail.pop()).count(), STEPS - 1);
    }

    #[test]
    fn typing_takes_back_only_what_it_did() {
        let mut trail = Trail::default();
        trail.keep('a');
        let before = trail.kept();
        trail.keep('b');
        trail.keep('c');
        assert_eq!(trail.drop_since(before), ['c', 'b']);
        assert!(trail.drop_since(before).is_empty());
        assert_eq!(trail.pop(), Some('a'));
    }
}
