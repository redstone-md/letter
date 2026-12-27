use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    time::{Duration, Instant},
};

use gpui::{AnimationExt, AnyElement, ease_out_quint, prelude::*, px};

/// Longer than any entrance, so that no animation is cut short.
const WINDOW: Duration = Duration::from_millis(700);
const SLIDE: Duration = Duration::from_millis(340);
const STAGGER: Duration = Duration::from_millis(11);
/// Rows never start invisible: an empty frame would look like a flash.
const FAINTEST: f32 = 0.3;
/// Rows beyond the first screen do not wait any longer.
const LAST_STAGGERED: usize = 18;
/// Longer ways look like a jump anyway.
const LONGEST_SLIDE: f32 = 12.;

/// Moves rows to their new places when a list changes, and lets the rows of a
/// new list rise in one after another.
///
/// Row heights are equal, so a change of the index is a distance.
#[derive(Default)]
pub struct ListMotion {
    rows: HashMap<u64, usize>,
    change: usize,
    changed_at: Option<Instant>,
    /// `None` when the whole list is new.
    shifts: Option<HashMap<u64, f32>>,
}

impl ListMotion {
    pub fn key(value: impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    /// Compares the rows with those shown before.
    pub fn follow(&mut self, keys: impl Iterator<Item = u64>, is_new_list: bool) {
        let rows: HashMap<u64, usize> = keys.enumerate().map(|(index, key)| (key, index)).collect();
        if rows == self.rows && !is_new_list {
            return;
        }
        self.shifts = (!is_new_list).then(|| {
            rows.iter()
                .filter_map(|(key, index)| {
                    // A new row rises from below by half its height.
                    let from = self.rows.get(key).map_or(0.5, |old| {
                        (*old as f32 - *index as f32).clamp(-LONGEST_SLIDE, LONGEST_SLIDE)
                    });
                    (from != 0.).then_some((*key, from))
                })
                .collect()
        });
        self.rows = rows;
        self.change += 1;
        self.changed_at = Some(Instant::now());
    }

    pub fn apply(&self, row: AnyElement, key: u64, position: usize, height: f32) -> AnyElement {
        // Rows scrolled into view later must not replay the change.
        if self.changed_at.is_none_or(|at| at.elapsed() > WINDOW) {
            return row;
        }
        let (from, delay, fades) = match &self.shifts {
            None => (0.35, STAGGER * position.min(LAST_STAGGERED) as u32, true),
            Some(shifts) => match shifts.get(&key) {
                Some(from) => (*from, Duration::ZERO, *from == 0.5),
                None => return row,
            },
        };
        let total = delay + SLIDE;
        let waiting = delay.div_duration_f32(total);
        let ease = ease_out_quint();
        let distance = from * height;
        gpui::div()
            .w_full()
            .child(gpui::div().relative().w_full().child(row).with_animation(
                ("row-motion", self.change),
                gpui::Animation::new(total),
                move |row, progress| {
                    let done = ease(((progress - waiting) / (1. - waiting)).clamp(0., 1.));
                    row.top(px((1. - done) * distance))
                        .when(fades, |row| row.opacity(FAINTEST + (1. - FAINTEST) * done))
                },
            ))
            .id(("moving-row", key))
            .into_any_element()
    }
}
