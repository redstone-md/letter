//! What a search does when nothing has all that was asked for.

use super::{Search, expression::Term, index::is_spelled, plan::Plan, spelling, walk::Found};
use crate::domain::query::{Chip, Correction, Obstacle, SearchQuery, other_layouts};

/// Of a query with more chips, only the first ones can be named as obstacle.
const MAX_OBSTACLES: usize = 8;

impl Search<'_> {
    /// The words in another keyboard layout, if they find something.
    pub fn other_layout(&self) -> rusqlite::Result<Option<Vec<String>>> {
        let known = self
            .query
            .words
            .iter()
            .map(|word| self.is_known(Term::new(word).as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        for words in other_layouts(&self.query.words, &known) {
            let query = SearchQuery {
                words,
                ..self.query.clone()
            };
            let plan = Plan::new(self.connection, &query)?;
            if !self.may_be_known(&plan.words)? {
                continue;
            }
            if !plan.words.is_empty() && !self.up_to(1, &plan)?.ids.is_empty() {
                return Ok(Some(query.words));
            }
        }
        Ok(None)
    }

    /// The query with similar words. First only words that stand in no message
    /// are changed. If that finds nothing, all are: others make the same
    /// mistakes, so a wrong word can be known. When the words alone find
    /// something, the chips are the reason and no word is.
    pub fn repaired(
        &self,
        plan: &Plan,
    ) -> rusqlite::Result<Option<(Plan, Found, Vec<Correction>)>> {
        for changes_known in [false, true] {
            if changes_known && self.words_find_something()? {
                break;
            }
            let mut repaired = plan.clone();
            let mut corrected = Vec::new();
            for term in repaired.terms_mut() {
                let is_known = self.is_known(Some(term))?;
                if is_known && !changes_known {
                    continue;
                }
                let Some(word) = term.single() else { continue };
                let similar = spelling::similar(self.connection, word)?;
                if !similar.is_empty() {
                    corrected.push(Correction {
                        word: term.typed.clone(),
                        instead: similar.clone(),
                        is_known,
                    });
                    term.others = similar;
                }
            }
            if corrected.is_empty() {
                continue;
            }
            let found = self.all(&repaired)?;
            if !found.ids.is_empty() {
                return Ok(Some((repaired, found, corrected)));
            }
        }
        Ok(None)
    }

    /// The words when each of them is known and none is the reason alone.
    pub fn words_apart(&self) -> rusqlite::Result<Vec<String>> {
        let words = &self.query.words;
        if words.len() < 2 || self.words_find_something()? {
            return Ok(Vec::new());
        }
        for word in words {
            if !self.is_known(Term::new(word).as_ref())? {
                return Ok(Vec::new());
            }
        }
        Ok(words.clone())
    }

    fn words_find_something(&self) -> rusqlite::Result<bool> {
        let mut query = self.query.clone();
        let is_name = |chip: &Chip| matches!(chip, Chip::From(_) | Chip::To(_) | Chip::Person(_));
        query.chips.retain(is_name);
        if query == *self.query {
            return Ok(false);
        }
        let plan = Plan::new(self.connection, &query)?;
        Ok(!self.up_to(1, &plan)?.ids.is_empty())
    }

    /// Spares a search for words that no message has.
    fn may_be_known(&self, terms: &[Term]) -> rusqlite::Result<bool> {
        for word in terms.iter().filter_map(Term::single) {
            if is_spelled(word) && !spelling::is_known(self.connection, word)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The chip without which most is found.
    pub fn obstacle(&self) -> rusqlite::Result<Option<Obstacle>> {
        let mut worst: Option<Obstacle> = None;
        for (index, chip) in self.query.chips.iter().enumerate().take(MAX_OBSTACLES) {
            let mut query = self.query.clone();
            query.chips.remove(index);
            let plan = Plan::new(self.connection, &query)?;
            let found_without = self.all(&plan)?.ids.len() as u64;
            if found_without > worst.as_ref().map_or(0, |worst| worst.found_without) {
                worst = Some(Obstacle {
                    chip: chip.clone(),
                    found_without,
                });
            }
        }
        Ok(worst)
    }

    /// Numbers and phrases are not in the vocabulary, so they count as
    /// unknown.
    fn is_known(&self, term: Option<&Term>) -> rusqlite::Result<bool> {
        match term.and_then(Term::single) {
            Some(word) => spelling::is_known(self.connection, word),
            None => Ok(false),
        }
    }
}
