//! The mails of an entry, read when somebody opens it.

use std::collections::HashSet;

use letter_core::MessageKey;
use letter_mail::{JobId, JobLog, MailStore, MessageId, MessageSummary};
use letter_work::WorkStore;

use super::{
    entry::{Inside, Row},
    words::outcome_words,
};

/// More than this is no list to look through.
pub const SHOWN: usize = 200;

/// The first rows, and how many more there are.
pub type Rows = (Vec<Row>, u64);

pub fn read(store: &MailStore, work: &WorkStore, inside: &Inside) -> anyhow::Result<Rows> {
    match inside {
        Inside::Nothing => Ok((Vec::new(), 0)),
        Inside::Decisions(rows) => Ok((rows.to_vec(), 0)),
        Inside::Mails(ids) => {
            let shown: Vec<MessageId> = ids.iter().take(SHOWN).copied().collect();
            let rows = store.rows_of(&shown)?.into_iter();
            let hidden = ids.len().saturating_sub(SHOWN) as u64;
            Ok((
                rows.map(|mail| row(Some(mail), String::new())).collect(),
                hidden,
            ))
        }
        Inside::Job(job) => of_job(store, work, *job),
    }
}

/// What went wrong stands first, because that is what one looks for.
fn of_job(store: &MailStore, work: &WorkStore, job: JobId) -> anyhow::Result<Rows> {
    let find = |key: &MessageKey| -> anyhow::Result<Option<MessageSummary>> {
        let newest: Vec<_> = store.ids_of(key)?.last().copied().into_iter().collect();
        Ok(store.rows_of(&newest)?.pop())
    };
    let mut rows = Vec::new();
    let mut listed = HashSet::new();
    for trouble in work.job_troubles(job, SHOWN)? {
        let words = outcome_words(trouble.outcome, trouble.error.as_deref());
        let mut trouble_row = row(find(&trouble.message)?, words);
        trouble_row.is_trouble = true;
        rows.push(trouble_row);
        listed.insert(trouble.message);
    }
    let total = work.job(job)?.map_or(0, |job| job.tally.total);
    let steps = JobLog::steps(work, job)?.into_iter();
    let others = steps.flat_map(|step| step.content.items);
    let others = others.filter(|item| !listed.contains(&item.key));
    for item in others.take(SHOWN - rows.len()) {
        rows.push(row(find(&item.key)?, String::new()));
    }
    let hidden = u64::from(total).saturating_sub(rows.len() as u64);
    Ok((rows, hidden))
}

fn row(mail: Option<MessageSummary>, note: String) -> Row {
    let (id, who, subject) = match mail {
        Some(mail) => (
            Some(mail.id),
            mail.from.display_name().to_owned(),
            mail.subject,
        ),
        None => (None, String::new(), super::words::gone()),
    };
    Row {
        mail: id,
        who,
        subject,
        note,
        decision: None,
        is_trouble: false,
    }
}
