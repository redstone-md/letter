//! The measures of the pile in its own space.

use super::facts::PileFacts;

/// The room of the pile.
pub const LENGTH: f32 = 1240.;
/// So many mails fill the room; fewer make a shorter block.
const FULL: f32 = 2000.;
/// The block of a few dozen mails, as a share of the room.
const SHORTEST: f32 = 0.3;
pub const DEPTH: f32 = 170.;
const GAP: f32 = 10.;
/// A handful among thousands still has to be seen.
const THINNEST: f32 = 14.;
/// Between two sheets of the block, of which each stands for many mails.
const SHEET: f32 = 14.;
/// Found sheets of one part can be told apart from this distance on.
const APART: f32 = 9.;
/// So many found mails of a part have a sheet each. More of them share sheets,
/// or 300 among 16 000 would make the whole block yellow.
const APART_EACH: usize = 3;
/// Groups differ a little in height, like real piles.
const HEIGHTS: [f32; 6] = [116., 106., 118., 100., 112., 96.];

/// The part of one group.
#[derive(Debug, Clone, PartialEq)]
pub struct Slab {
    pub x: f32,
    pub width: f32,
    pub height: f32,
    /// How uneven the sheets are on top: a place and a share of the height.
    pub sheets: Vec<(f32, f32)>,
}

/// A found mail: where it stands, and in which part. Neighbours in the list may
/// share a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tab {
    pub x: f32,
    pub slab: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shape {
    pub slabs: Vec<Slab>,
    /// One for each found mail, in their order.
    pub tabs: Vec<Option<Tab>>,
}

impl Shape {
    pub fn of(facts: &PileFacts) -> Self {
        let slabs = slabs(facts);
        let mut seen = vec![0_usize; slabs.len()];
        let tabs = facts.found.iter().map(|found| {
            let slab = (*found)?;
            let part = slabs.get(slab)?;
            let all = facts.found_in(slab);
            let places = places(all, part.sheets.len(), facts.groups[slab].count);
            let share = ((seen[slab] * places / all) as f32 + 0.5) / places as f32;
            seen[slab] += 1;
            Some(Tab {
                x: part.x + part.width * share,
                slab,
            })
        });
        Self {
            tabs: tabs.collect(),
            slabs,
        }
    }
}

/// How many sheets of a part are yellow: as many of its sheets as there are
/// found mails among its mails.
fn places(found: usize, sheets: usize, mails: u64) -> usize {
    let share = (found * sheets) as f32 / mails.max(1) as f32;
    (share.ceil() as usize).max(APART_EACH).min(found)
}

fn length(facts: &PileFacts) -> f32 {
    LENGTH * (facts.total() as f32 / FULL).sqrt().clamp(SHORTEST, 1.)
}

/// The length of a part is its share of the mails. What the thinnest parts get
/// on top is taken from the others.
fn lengths(facts: &PileFacts) -> Vec<f32> {
    let gaps = GAP * facts.groups.len().saturating_sub(1) as f32;
    let free = length(facts) - gaps;
    let total = facts.total().max(1) as f32;
    let parts = facts.groups.iter().enumerate().map(|(index, group)| {
        let apart = facts.found_in(index).min(APART_EACH) as f32 * APART;
        let least = apart.max(THINNEST);
        (free * group.count as f32 / total, least)
    });
    let parts: Vec<_> = parts.collect();
    let is_thin = |(share, least): &&(f32, f32)| share < least;
    let thin: f32 = parts.iter().filter(is_thin).map(|part| part.1).sum();
    let others = parts.iter().filter(|part| !is_thin(part));
    let others: f32 = others.map(|part| part.0).sum();
    let left = (free - thin) / others.max(1.);
    let length = |part| {
        if is_thin(&part) {
            part.1
        } else {
            part.0 * left
        }
    };
    parts.iter().map(length).collect()
}

fn slabs(facts: &PileFacts) -> Vec<Slab> {
    let mut x = -LENGTH / 2.;
    let counts = facts.groups.iter().map(|group| group.count);
    let lengths = lengths(facts)
        .into_iter()
        .zip(HEIGHTS.iter().cycle())
        .zip(counts);
    // Always the same unevenness, so that nothing trembles.
    let mut dice = 42_u64;
    lengths
        .map(|((width, height), mails)| {
            // Never more sheets than there are mails.
            let most = usize::try_from(mails).unwrap_or(usize::MAX).max(1);
            let count = ((width / SHEET).round().max(3.) as usize).min(most);
            let sheets = (0..=count).map(|sheet| {
                dice = dice * 16_807 % 2_147_483_647;
                let low = 1. - (dice % 1000) as f32 / 1000. * 0.08;
                (x + width * sheet as f32 / count as f32, low)
            });
            let slab = Slab {
                x,
                width,
                height: *height,
                sheets: sheets.collect(),
            };
            x += width + GAP;
            slab
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{super::facts::PileGroup, *};

    fn facts(counts: &[u64], found: &[usize]) -> PileFacts {
        let groups = counts.iter().map(|count| PileGroup {
            name: "a".into(),
            count: *count,
        });
        PileFacts::new(groups.collect(), found, "rest")
    }

    #[test]
    fn length_is_the_number_and_the_thinnest_part_is_still_there() {
        let shape = Shape::of(&facts(&[31_240, 15_620, 3], &[0, 0, 2]));
        let [large, half, tiny] = &shape.slabs[..] else {
            panic!("three parts");
        };
        assert!((large.width / half.width - 2.).abs() < 0.001);
        assert_eq!(tiny.width, THINNEST);
        let end = tiny.x + tiny.width;
        assert!((end - LENGTH / 2.).abs() < 0.01, "{end}");
        let at: Vec<_> = shape.tabs.iter().flatten().map(|tab| tab.slab).collect();
        assert_eq!(at, [0, 0, 2]);
        assert!(shape.tabs[0].map(|tab| tab.x) < shape.tabs[1].map(|tab| tab.x));
    }

    /// 274 of 16 000 mails were one yellow block before.
    #[test]
    fn many_found_mails_stay_in_proportion() {
        let found: Vec<_> = (0..274).map(|mail| mail % 2).collect();
        let shape = Shape::of(&facts(&[12_000, 4_000], &found));
        assert_eq!(shape.tabs.iter().flatten().count(), 274);
        let mut places: Vec<_> = shape.tabs.iter().flatten().map(|tab| tab.x).collect();
        places.sort_by(f32::total_cmp);
        places.dedup();
        let sheets: usize = shape.slabs.iter().map(|slab| slab.sheets.len()).sum();
        assert!(places.len() * 10 < sheets, "{} of {sheets}", places.len());
    }

    #[test]
    fn an_empty_mailbox_has_no_pile() {
        assert_eq!(Shape::of(&facts(&[], &[])), Shape::default());
        assert_eq!(Shape::of(&facts(&[0], &[0])).tabs, [None]);
    }
}
