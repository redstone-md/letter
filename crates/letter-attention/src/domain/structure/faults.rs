//! Reports of programs. Their words stay English or follow one form wherever
//! the program runs.

use std::{ops::Range, sync::LazyLock};

use crate::domain::expression::Expression;

/// One of these is enough. Only ASCII word limits: the others make the search
/// many times slower in Cyrillic text.
static CERTAIN: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(concat!(
        r"(?m)(?-u:\b)(?i:exit(?:ed)?(?: with)?(?: code| status)?|exit-code)[ :=]+[1-9]\d{0,2}(?-u:\b)",
        // A line that begins with the word for a fault in capitals.
        r"|^[ \t]*(?:\[[^\]\n]{1,30}\][ \t]*)?(?:ERROR|FATAL|CRITICAL|PROBLEM|DOWN|FEHLER|ОШИБКА|ПОМИЛКА|CHYBA|BŁĄD|HIBA|EROARE)[ \t]*:",
        // The state that monitors put before a subject.
        r"|\[(?:DOWN|CRITICAL|PROBLEM|FAILED|СБОЙ|ЗБІЙ|ПРОБЛЕМА|VÝPADEK|FIRING(?::\d+)?)\]",
        // A disk array that lost a member.
        r"|\[(?:U+_[U_]*|_[U_]*U[U_]*)\]",
        r"|(?-u:\b)(?i:run|job|build|pipeline|deploy(?:ment)?|workflow|backup|cron job)s? (?i:has |have )?(?i:failed)[ \t]*(?:[:.!(-]|$)",
        r"|(?i:some|all) jobs (?:were not successful|have failed)",
    ))
    .expect("constant pattern")
});
/// Two different ones are needed: people write about them as well.
static LIKELY: LazyLock<Vec<Expression>> = LazyLock::new(|| {
    [
        r"Permission denied",
        r"No space left on device",
        r"(?i)(?-u:\b)connection (?:refused|timed out|reset)(?-u:\b)",
        r"(?-u:\b)(?:AccessDenied|Unauthorized|Forbidden)(?-u:\b)",
        r"(?-u:\b)HTTP(?:/\d(?:\.\d)?)?[ :]+5\d\d(?-u:\b)",
        // The line of `df` for a disk without room.
        r"(?m)[ \t]0[ \t]+100%[ \t]+/",
        r"(?m):[ \t]+(?:Failed|FAILED)(?-u:\b)",
        r"(?m)^[ \t]*(?:tar|rsync|pg_dump|mysqldump|curl|ssh|borg|restic): .*(?-u:\b)(?i:error|cannot|denied)(?-u:\b)",
    ]
    .iter()
    .map(|pattern| Expression::new(pattern).expect("constant pattern"))
    .collect()
});
/// Marks of monitors for a fault that is over.
static OVER: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"(?i)\[(?:ok|resolved|solved|recovered|recovery|fixed|closed|up)\]|^\W*(?:resolved|recovered|recovery|ok)(?-u:\b)[ \t]*[:|-]",
    )
    .expect("constant pattern")
});
static ALL_WELL: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"(?i)(?-u:\b)(?:exit(?:ed)?(?: with)?(?: code| status)?|exit-code)[ :=]+0(?-u:\b)",
    )
    .expect("constant pattern")
});

/// Whether the subject says that the reported fault is over.
pub(crate) fn is_marked_over(subject: &str) -> bool {
    OVER.is_match(subject)
}

/// The words in which a program says that it failed.
pub(crate) fn fault(piece: &str) -> Option<Range<usize>> {
    if ALL_WELL.is_match(piece) {
        return None;
    }
    if let Some(found) = CERTAIN.find(piece) {
        return Some(trimmed(piece, found.range()));
    }
    let mut likely = LIKELY.iter().filter_map(|pattern| pattern.find(piece));
    let first = likely.next()?;
    likely.next().map(|_| trimmed(piece, first.range()))
}

/// The words without the space that led to them.
fn trimmed(piece: &str, found: Range<usize>) -> Range<usize> {
    let words = piece.get(found.clone()).unwrap_or_default();
    let start = found.start + words.len() - words.trim_start().len();
    start..start + words.trim().len()
}

/// Builds the patterns before the first mail waits for them.
pub(crate) fn prepare() {
    for pattern in [&CERTAIN, &OVER, &ALL_WELL] {
        LazyLock::force(pattern);
    }
    LazyLock::force(&LIKELY);
}
