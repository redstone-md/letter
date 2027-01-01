//! Regular expressions that give back what their searches needed.

use std::{
    borrow::Cow,
    sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard},
};

use regex::{Captures, Error, Match, Regex, RegexBuilder, Replacer};

/// Everything that was built, so that all of it can rest.
static BUILT: Mutex<Vec<Arc<RwLock<Regex>>>> = Mutex::new(Vec::new());

/// Every pattern of this crate is one. It is built once for the whole run. A
/// `Regex` keeps the states it has found for every thread that ever searched
/// with it. For all rules together that is more than everything else in the
/// program, and it never lets go of them.
#[derive(Debug)]
pub(crate) struct Expression(Arc<RwLock<Regex>>);

impl Expression {
    pub fn new(pattern: &str) -> Result<Self, Error> {
        Regex::new(pattern).map(Self::keep)
    }

    /// With room for so many bytes of states. Beyond it they are found anew.
    pub fn with_room(pattern: &str, states: usize) -> Result<Self, Error> {
        let mut builder = RegexBuilder::new(pattern);
        builder.dfa_size_limit(states).build().map(Self::keep)
    }

    fn keep(regex: Regex) -> Self {
        let own = Arc::new(RwLock::new(regex));
        let mut built = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
        built.push(Arc::clone(&own));
        Self(own)
    }

    fn regex(&self) -> RwLockReadGuard<'_, Regex> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.regex().is_match(text)
    }

    pub fn find<'t>(&self, text: &'t str) -> Option<Match<'t>> {
        self.regex().find(text)
    }

    pub fn find_iter<'t>(&self, text: &'t str) -> impl Iterator<Item = Match<'t>> + use<'t> {
        let found: Vec<_> = self.regex().find_iter(text).collect();
        found.into_iter()
    }

    pub fn captures<'t>(&self, text: &'t str) -> Option<Captures<'t>> {
        self.regex().captures(text)
    }

    pub fn captures_iter<'t>(&self, text: &'t str) -> impl Iterator<Item = Captures<'t>> + use<'t> {
        let found: Vec<_> = self.regex().captures_iter(text).collect();
        found.into_iter()
    }

    pub fn split<'t>(&self, text: &'t str) -> impl Iterator<Item = &'t str> + use<'t> {
        let pieces: Vec<_> = self.regex().split(text).collect();
        pieces.into_iter()
    }

    pub fn replace_all<'t>(&self, text: &'t str, new: impl Replacer) -> Cow<'t, str> {
        self.regex().replace_all(text, new)
    }
}

/// Forgets the states of all expressions. The next search finds its own again,
/// which takes milliseconds.
pub(crate) fn rest() {
    let built = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
    for own in built.iter() {
        let mut regex = own.write().unwrap_or_else(PoisonError::into_inner);
        // A clone shares the program and begins without states.
        let fresh = regex.clone();
        *regex = fresh;
    }
}
