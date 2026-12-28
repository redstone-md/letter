//! Finds the message that a server cannot deliver among those asked for
//! together with it.

use super::faults::Trouble;
use crate::infrastructure::imap::Depth;

/// What is known about the messages of one folder that made trouble.
#[derive(Debug, Default)]
pub(super) struct Suspicion {
    /// One of these cannot be read. In ascending order.
    suspects: Vec<u32>,
    /// Asked for when the connection was lost. Once proves nothing.
    lost: Vec<u32>,
    /// The body of this one cannot be read; its headers may do.
    bare: Option<u32>,
    /// Nothing of these can be read, and nobody was told yet.
    hopeless: Vec<u32>,
    /// Hopeless messages without a readable one between them.
    in_a_row: u32,
}

impl Suspicion {
    /// How many of the newest messages in `open` to ask for next. Sound ones
    /// do not wait for the suspects behind them.
    pub fn share(&self, open: &[u32], usual: usize) -> usize {
        let is_sound =
            |uid: &&u32| self.suspects.binary_search(uid).is_err() && !self.hopeless.contains(uid);
        let sound = open.iter().rev().take_while(is_sound).count();
        if sound > 0 {
            return sound.min(usual);
        }
        let suspects = open.iter().rev().take_while(|uid| !is_sound(uid));
        (suspects.count() / 2).clamp(1, usual)
    }

    /// The headers must do for a message whose body cannot be read.
    pub fn depth(&self, asked: &[u32], depth: Depth) -> Depth {
        match (asked, self.bare) {
            ([uid], Some(bare)) if *uid == bare => Depth::Headers,
            _ => depth,
        }
    }

    /// These failed before, so each is asked for alone and once.
    pub fn suspect(&mut self, uids: &[u32]) {
        self.suspects.extend(uids);
        self.suspects.sort_unstable();
        self.suspects.dedup();
        self.lost.extend(uids);
    }

    pub fn passed(&mut self, asked: &[u32]) {
        self.suspects.retain(|uid| !asked.contains(uid));
        self.lost.retain(|uid| !asked.contains(uid));
        self.bare = self.bare.filter(|uid| !asked.contains(uid));
        self.in_a_row = 0;
    }

    /// Notes a failure. Returns whether another question is worth asking now;
    /// otherwise the trouble may lie elsewhere and pass by itself.
    pub fn stumbled(&mut self, asked: &[u32], depth: Depth, trouble: Trouble) -> bool {
        let is_searching = !asked.is_empty()
            && asked
                .iter()
                .all(|uid| self.suspects.binary_search(uid).is_ok());
        let is_again = asked.iter().any(|uid| self.lost.contains(uid));
        if trouble == Trouble::Line && !is_searching && !is_again {
            self.lost = asked.to_vec();
            return false;
        }
        self.lost.retain(|uid| !asked.contains(uid));
        self.suspects = asked.to_vec();
        if let [uid] = asked {
            if depth == Depth::Headers {
                self.bare = None;
                self.suspects.clear();
                self.hopeless.push(*uid);
                self.in_a_row += 1;
            } else {
                self.bare = Some(*uid);
            }
        }
        true
    }

    /// The newest message in `open`, when nothing of it can be read.
    pub fn take_hopeless(&mut self, open: &[u32]) -> Option<u32> {
        let newest = open.last()?;
        let index = self.hopeless.iter().position(|uid| uid == newest)?;
        Some(self.hopeless.swap_remove(index))
    }

    /// After many failures in a row the folder or the line is to blame.
    pub fn has_many(&self, limit: u32) -> bool {
        self.in_a_row >= limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads all of `open` from a server that loses the connection over `bad`,
    /// and returns what was read, what was hopeless and how often it broke.
    fn read(open: &[u32], bad: &[u32], trouble: Trouble) -> (Vec<u32>, Vec<u32>, usize) {
        let mut suspicion = Suspicion::default();
        let mut open = open.to_vec();
        let (mut read, mut hopeless, mut failures) = (Vec::new(), Vec::new(), 0);
        while !open.is_empty() {
            if let Some(uid) = suspicion.take_hopeless(&open) {
                hopeless.push(uid);
                open.pop();
                continue;
            }
            let start = open.len() - suspicion.share(&open, 25);
            let asked = open[start..].to_vec();
            if asked.iter().any(|uid| bad.contains(uid)) {
                failures += 1;
                let depth = suspicion.depth(&asked, Depth::Body);
                suspicion.stumbled(&asked, depth, trouble);
            } else {
                suspicion.passed(&asked);
                read.extend(asked);
                open.truncate(start);
            }
        }
        read.sort_unstable();
        (read, hopeless, failures)
    }

    #[test]
    fn everything_but_the_broken_messages_is_read_after_few_attempts() {
        let open: Vec<u32> = (1..=100).collect();
        for trouble in [Trouble::Line, Trouble::Answer, Trouble::Refusal] {
            let (found, hopeless, failures) = read(&open, &[60, 98], trouble);
            assert_eq!(found.len(), 98, "{trouble:?}");
            assert_eq!(hopeless, [98, 60]);
            assert!(failures <= 20, "{failures} failures");
        }
    }

    #[test]
    fn one_lost_connection_accuses_nobody() {
        let mut suspicion = Suspicion::default();
        assert!(!suspicion.stumbled(&[1, 2, 3], Depth::Body, Trouble::Line));
        assert_eq!(suspicion.share(&[1, 2, 3], 25), 3);
    }
}
