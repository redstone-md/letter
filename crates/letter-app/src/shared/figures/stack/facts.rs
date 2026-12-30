//! What the pile shows, without a measure in it.

use gpui::SharedString;

/// More groups would be too thin to be told apart.
const MOST_GROUPS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PileGroup {
    pub name: SharedString,
    pub count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PileFacts {
    pub(super) groups: Vec<PileGroup>,
    /// For each found mail the group it lies in.
    pub(super) found: Vec<Option<usize>>,
}

impl PileFacts {
    /// `found` names the group of each found mail by its number in `groups`,
    /// in the order of the list on the page. The largest groups come first;
    /// when there are too many, the smallest ones become one, called `rest`.
    pub fn new(groups: Vec<PileGroup>, found: &[usize], rest: impl Into<SharedString>) -> Self {
        let mut order: Vec<usize> = (0..groups.len())
            .filter(|group| groups[*group].count > 0)
            .collect();
        order.sort_by_key(|group| std::cmp::Reverse(groups[*group].count));
        let is_crowded = order.len() > MOST_GROUPS;
        let own = if is_crowded {
            MOST_GROUPS - 1
        } else {
            order.len()
        };
        let mut shown: Vec<_> = order[..own]
            .iter()
            .map(|group| groups[*group].clone())
            .collect();
        if is_crowded {
            shown.push(PileGroup {
                name: rest.into(),
                count: order[own..].iter().map(|group| groups[*group].count).sum(),
            });
        }
        let place = |group: &usize| {
            let position = order.iter().position(|other| other == group)?;
            Some(position.min(shown.len() - 1))
        };
        Self {
            found: found.iter().map(place).collect(),
            groups: shown,
        }
    }

    /// How many of the found mails lie in this group.
    pub(super) fn found_in(&self, group: usize) -> usize {
        let here = self.found.iter().filter(|found| **found == Some(group));
        here.count()
    }

    pub fn total(&self) -> u64 {
        self.groups.iter().map(|group| group.count).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &'static str, count: u64) -> PileGroup {
        PileGroup {
            name: name.into(),
            count,
        }
    }

    #[test]
    fn small_groups_are_joined_and_nothing_is_lost() {
        let counts = [5, 900, 0, 40, 30, 20, 10, 7];
        let groups = counts.map(|count| group("a", count)).to_vec();
        let facts = PileFacts::new(groups, &[1, 0, 7, 2], "other");
        let shown: Vec<_> = facts.groups.iter().map(|group| group.count).collect();
        assert_eq!(shown, [900, 40, 30, 20, 10, 12]);
        assert_eq!(facts.total(), counts.iter().sum::<u64>());
        assert_eq!(facts.groups[5].name, "other");
        // A found mail of an empty group stands nowhere in the pile.
        assert_eq!(facts.found, [Some(0), Some(5), Some(5), None]);
    }
}
