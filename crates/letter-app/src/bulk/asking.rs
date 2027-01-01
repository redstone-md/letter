//! A plan from the key that asks for it to the yes or the no.

use std::{collections::HashMap, sync::Arc, time::Duration};

use gpui::{AppContext, Context, Task};
use letter_mail::{MessageId, MessageSummary};

use super::{
    act::BulkAct,
    plan::{Plan, Sort, Sorter},
    running::LARGE,
};
use crate::{
    session::Session,
    shared::{patience::LongWait, plural::plural},
};

/// Rows that a line shows as examples of what would change.
const SAMPLES: usize = 3;
/// What is left out can be looked through, as far as a sheet has room for it.
const LOOKED_THROUGH: usize = 200;

/// What the sheet is about.
#[derive(Clone)]
pub struct Asked {
    pub act: BulkAct,
    pub ids: Arc<Vec<MessageId>>,
    /// The list it was asked from.
    pub scope: String,
    /// `None` while the mails are looked at.
    pub plan: Option<Plan>,
    /// The line whose mails are shown.
    pub opened: Option<Sort>,
    pub rows: HashMap<Sort, Arc<Vec<MessageSummary>>>,
}

/// `Session::area::<PlanState>()`.
#[derive(Default)]
pub struct PlanState {
    asked: Option<Asked>,
    /// Since the yes, until the job has a line of its own.
    accepted: Option<LongWait>,
    /// Set once the job was given away.
    handing_over: Option<Task<()>>,
}

/// So long at most the job may take to come into sight.
const HANDING_OVER: Duration = Duration::from_secs(1);

impl Session {
    pub fn asked(&self) -> Option<&Asked> {
        self.area::<PlanState>()?.asked.as_ref()
    }

    pub(super) fn asked_mut(&mut self) -> Option<&mut Asked> {
        self.area_mut::<PlanState>().asked.as_mut()
    }

    /// Whether the mails of a yes are still looked through, and for long.
    pub(super) fn is_accepting(&self) -> bool {
        let accepted = self.area::<PlanState>().and_then(|it| it.accepted.as_ref());
        accepted.is_some_and(LongWait::is_long)
    }

    pub(super) fn end_accepting(&mut self) {
        let state = self.area_mut::<PlanState>();
        (state.accepted, state.handing_over) = (None, None);
    }

    /// A large job is in sight. Before the one of the last yes was given away
    /// it is another one.
    pub(super) fn see_large_job(&mut self) {
        if self.area_mut::<PlanState>().handing_over.is_some() {
            self.end_accepting();
        }
    }

    /// The line of a large job follows once it is written down.
    fn hand_over(&mut self, count: usize, cx: &mut Context<Self>) {
        if count < LARGE as usize {
            return self.end_accepting();
        }
        let handing_over = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HANDING_OVER).await;
            this.update(cx, |session, cx| {
                session.end_accepting();
                cx.notify();
            })
            .ok();
        });
        self.area_mut::<PlanState>().handing_over = Some(handing_over);
    }

    /// Shows what an act would do to these mails. Nothing happens before the
    /// user says yes, and what arrives meanwhile is no part of it.
    pub fn ask_about(&mut self, act: BulkAct, ids: Arc<Vec<MessageId>>, cx: &mut Context<Self>) {
        let services = self.services.clone();
        let (asked_act, asked) = (act.clone(), ids.clone());
        self.area_mut::<PlanState>().asked = Some(Asked {
            act,
            ids: ids.clone(),
            scope: self.list_name(),
            plan: None,
            opened: None,
            rows: HashMap::new(),
        });
        cx.notify();
        let sorting = cx.background_spawn(async move {
            Sorter::plan(asked_act, &asked, &services.store, &services.work)
        });
        cx.spawn(async move |this, cx| {
            let sorted = sorting.await;
            this.update(cx, |session, cx| {
                match sorted {
                    Ok(plan) => {
                        if let Some(asked) = session.asked_about(&ids) {
                            asked.plan = Some(plan);
                        }
                    }
                    Err(error) => {
                        if session.asked_about(&ids).is_some() {
                            session.area_mut::<PlanState>().asked = None;
                            session.report(error);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Another plan may have opened meanwhile.
    fn asked_about(&mut self, ids: &Arc<Vec<MessageId>>) -> Option<&mut Asked> {
        self.asked_mut()
            .filter(|asked| Arc::ptr_eq(&asked.ids, ids))
    }

    pub fn withdraw_plan(&mut self, cx: &mut Context<Self>) {
        self.area_mut::<PlanState>().asked = None;
        cx.notify();
    }

    /// Yes. Without a single mail to change it stays open.
    pub fn accept_plan(&mut self, cx: &mut Context<Self>) {
        let plan = self.asked().and_then(|asked| asked.plan.as_ref());
        if plan.is_none_or(|plan| plan.count() == 0) {
            return;
        }
        let asked = self.area_mut::<PlanState>().asked.take();
        let Some((ids, plan)) = asked.and_then(|asked| Some((asked.ids, asked.plan?))) else {
            return;
        };
        // The number of ticked rows would go on counting what is done.
        self.forget_selection();
        self.end_accepting();
        self.area_mut::<PlanState>().accepted = Some(LongWait::begin(cx));
        cx.notify();
        let services = self.services.clone();
        let checking = cx.background_spawn(async move {
            let now = Sorter::plan(plan.act.clone(), &ids, &services.store, &services.work)?;
            let (chosen, kept) = plan.chosen_still(&now);
            anyhow::Ok((plan.act, chosen, kept))
        });
        cx.spawn(async move |this, cx| {
            let checked = checking.await;
            this.update(cx, |session, cx| {
                match checked {
                    Ok((act, chosen, kept)) => {
                        session.hand_over(chosen.len(), cx);
                        if !chosen.is_empty() {
                            session.carry_out(act, chosen.into(), cx);
                        }
                        if kept > 0 {
                            session.tell(plural("bulk.kept_since", kept), cx);
                        }
                    }
                    Err(error) => {
                        session.end_accepting();
                        session.report(error);
                    }
                }
                // Marks change no row that would draw the window anew.
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn toggle_plan_line(&mut self, line: usize, cx: &mut Context<Self>) {
        let plan = self.asked_mut().and_then(|asked| asked.plan.as_mut());
        if let Some(plan) = plan {
            plan.toggle(line);
            cx.notify();
        }
    }

    /// Shows the mails of a line below it, or hides them.
    pub(super) fn open_plan_line(&mut self, line: usize, cx: &mut Context<Self>) {
        let Some(asked) = self.asked_mut() else {
            return;
        };
        let Some(line) = asked.plan.as_ref().and_then(|plan| plan.lines.get(line)) else {
            return;
        };
        let sort = line.sort;
        if asked.opened.take_if(|opened| *opened == sort).is_some() {
            return cx.notify();
        }
        asked.opened = Some(sort);
        cx.notify();
        if asked.rows.contains_key(&sort) {
            return;
        }
        let limit = if line.is_guarded() {
            LOOKED_THROUGH
        } else {
            SAMPLES
        };
        let wanted: Vec<_> = line.ids.iter().take(limit).copied().collect();
        let ids = asked.ids.clone();
        let store = self.services.store.clone();
        let reading = cx.background_spawn(async move { store.rows_of(&wanted) });
        cx.spawn(async move |this, cx| {
            let rows = reading.await;
            this.update(cx, |session, cx| {
                match rows {
                    Ok(rows) => {
                        if let Some(asked) = session.asked_about(&ids) {
                            asked.rows.insert(sort, Arc::new(rows));
                        }
                    }
                    Err(error) => session.report(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
