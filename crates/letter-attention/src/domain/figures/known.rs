//! Whether an account is one that the sender named before.

use crate::model::figure::Figure;

/// Accounts lie above all values and times of the day, each at its digest.
pub(super) const SURE: i64 = 2_000_000_000_000;
/// Numbers of which only their place can tell that they are accounts.
pub(super) const PERHAPS: i64 = 3_000_000_000_000;
/// Who named so many different ones, more than one in so many mails, names
/// others each time.
const MANY: usize = 5;

/// Whether the sender named accounts here before and never this one, although he
/// does not name another one each time.
pub(super) fn is_new(figure: Figure, earlier: &[Vec<Figure>]) -> bool {
    let known = known(figure, earlier);
    if !is_sure(figure.value) {
        // An invoice may be called so as well, but only an account stays the same.
        let is_steady = known.windows(2).all(|two| two[0] == two[1]);
        return known.len() >= MANY && is_steady && known[0] != figure.value;
    }
    !known.is_empty() && !known.contains(&figure.value) && !names_others(&known)
}

/// Whether nothing about this account is worth a look.
pub(super) fn is_usual(figure: Figure, earlier: &[Vec<Figure>]) -> bool {
    let is_known = !is_sure(figure.value) || !known(figure, earlier).is_empty();
    is_known && !is_new(figure, earlier)
}

pub(super) fn is_account(value: i64) -> bool {
    value >= SURE
}

fn is_sure(value: i64) -> bool {
    (SURE..PERHAPS).contains(&value)
}

/// The accounts that stood beside the same name or, where none did, all that the
/// sender named.
fn known(figure: Figure, earlier: &[Vec<Figure>]) -> Vec<i64> {
    let all = || earlier.iter().flatten();
    let here = all().filter(|other| other.place == figure.place && is_account(other.value));
    let here: Vec<i64> = here.map(|other| other.value).collect();
    if !here.is_empty() || !is_sure(figure.value) {
        return here;
    }
    let anywhere = all().filter(|other| is_sure(other.value));
    anywhere.map(|other| other.value).collect()
}

fn names_others(known: &[i64]) -> bool {
    let mut different = known.to_vec();
    different.sort_unstable();
    different.dedup();
    different.len() >= MANY && different.len() * MANY > known.len()
}
