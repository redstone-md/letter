use super::{
    Joined,
    draft::{consequence, due, objects},
    numbers,
    reminded::keep_nearest,
};
use crate::{
    domain::{place::context::Context, rules::Hits},
    model::{
        case::{CaseChange, CaseUpdate},
        deadline::DeadlineBasis,
    },
};

/// What a message that joins a case adds to it. The caller says what happens to
/// the state.
pub(crate) fn update(context: &Context, joined: &Joined, hits: &Hits) -> CaseUpdate {
    let case = &joined.case;
    let mut update = CaseUpdate {
        objects: objects(context),
        reasons: hits.reasons(),
        ..CaseUpdate::default()
    };
    if case.content.case_number.is_none() {
        update.case_number = numbers(context.facts).into_iter().next();
    }
    // An older message, read late, does not replace what a newer one said.
    let is_newest = context.at >= case.last_news_at;
    // The date of a forged mail must not count down in a real case.
    let may_set_date = context.is_sure() || !case.content.has_countdown;
    let is_set_by_user = case
        .content
        .due
        .as_ref()
        .is_some_and(|due| due.basis == DeadlineBasis::SetByUser);
    if may_set_date && !is_set_by_user && (is_newest || case.content.due.is_none()) {
        update.due = due(context);
    }
    if is_newest || case.content.consequence.is_none() {
        update.consequence = consequence(context);
    }
    keep_nearest(context, joined, &mut update);
    update
}

impl Joined {
    pub fn change(&self, update: CaseUpdate) -> CaseChange {
        CaseChange::Update {
            case: self.case.id,
            update: Box::new(update),
        }
    }
}
