//! Words that somebody may have meant when typing another one.

use std::sync::LazyLock;

use levenshtein_automata::{Distance, LevenshteinAutomatonBuilder, SINK_STATE};
use rusqlite::{Connection, OptionalExtension};

use super::index::is_spelled;

/// Two neighbouring letters in the wrong order are one mistake.
static ONE: LazyLock<LevenshteinAutomatonBuilder> =
    LazyLock::new(|| LevenshteinAutomatonBuilder::new(1, true));
static TWO: LazyLock<LevenshteinAutomatonBuilder> =
    LazyLock::new(|| LevenshteinAutomatonBuilder::new(2, true));

/// Words from this length on may have two mistakes.
const LONG: usize = 8;
/// So many spellings are searched at once.
const MAX_SPELLINGS: usize = 8;
/// So many places of the vocabulary are looked at, which bounds the time.
const MAX_LOOKS: usize = 20_000;

const FROM: &str = "SELECT word FROM vocabulary WHERE word >= CAST(?1 AS TEXT) LIMIT 1";

/// Whether some message has a word that begins like this one.
pub(super) fn is_known(connection: &Connection, word: &str) -> rusqlite::Result<bool> {
    let next: Option<String> = connection
        .prepare_cached(FROM)?
        .query_row([word.as_bytes()], |row| row.get(0))
        .optional()?;
    Ok(next.is_some_and(|next| next.starts_with(word)))
}

/// The words closest to this one, or whose beginnings are.
pub(super) fn similar(connection: &Connection, word: &str) -> rusqlite::Result<Vec<String>> {
    if !is_spelled(word) {
        return Ok(Vec::new());
    }
    let (builder, allowed) = if word.chars().count() < LONG {
        (&*ONE, 1)
    } else {
        (&*TWO, 2)
    };
    let beginnings = builder.build_prefix_dfa(word);
    let whole = builder.build_dfa(word);
    let mut found: Vec<(u8, u8, usize, String)> = Vec::new();
    let mut statement = connection.prepare_cached(FROM)?;
    let mut from: Vec<u8> = Vec::new();
    for _ in 0..MAX_LOOKS {
        let next: Option<String> = statement
            .query_row([from.as_slice()], |row| row.get(0))
            .optional()?;
        let Some(next) = next else { break };
        let mut state = beginnings.initial_state();
        let dead_end = next.bytes().position(|byte| {
            state = beginnings.transition(state, byte);
            state == SINK_STATE
        });
        from.clear();
        match dead_end {
            // No word with this beginning fits, so all of them are passed over.
            Some(end) => {
                from.extend_from_slice(&next.as_bytes()[..=end]);
                if let Some(last) = from.last_mut() {
                    *last += 1;
                }
            }
            None => {
                from.extend_from_slice(next.as_bytes());
                from.push(0);
                if let Distance::Exact(distance) = beginnings.distance(state)
                    && next != word
                {
                    let whole = whole.eval(&next).to_u8();
                    let length = next.chars().count().abs_diff(word.chars().count());
                    found.push((whole, distance, length, next));
                }
            }
        }
    }
    found.sort_unstable();
    // Complete words are better than ones that only begin alike, and one
    // mistake is likelier than two.
    let best = found
        .first()
        .map(|(whole, distance, ..)| (*whole, *distance));
    let is_best = |whole: u8, distance: u8| {
        best.is_some_and(|(best_whole, best_distance)| {
            whole == best_whole && (whole <= allowed || distance == best_distance)
        })
    };
    Ok(found
        .into_iter()
        .filter(|(whole, distance, ..)| is_best(*whole, *distance))
        .map(|(.., word)| word)
        .take(MAX_SPELLINGS)
        .collect())
}
