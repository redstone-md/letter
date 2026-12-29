//! A plan from the key that asks for it to the yes or the no.

use std::{collections::HashMap, sync::Arc};

use gpui::{AppContext, Context};
use letter_mail::{MessageId, MessageSummary};

use super::{
    act::BulkAct,
    plan::{Plan, Sort, Sorter},
};
use crate::{session::Session, shared::plural::plural};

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
pub struct PlanState(Option<Asked>);

impl Session {
    pub fn asked(&self) -> Option<&Asked> {
        self.area::<PlanState>()?.0.as_ref()
    }

    pub(super) fn asked_mut(&mut self) -> Option<&mut Asked> {
        self.area_mut::<PlanState>().0.as_mut()
    }

    /// Shows what an act would do to these mails. Nothing happens before the
    /// user says yes, and what arrives meanwhile is no part of it.
    pub fn ask_about(&mut self, act: BulkAct, ids: Arc<Vec<MessageId>>, cx: &mut Context<Self>) {
        let services = self.services.clone();
        let (asked_act, asked) = (act.clone(), ids.clone());
        self.area_mut::<PlanState>().0 = Some(Asked {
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
                            session.area_mut::<PlanState>().0 = None;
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
        self.area_mut::<PlanState>().0 = None;
        cx.notify();
    }

    /// Yes. Without a single mail to change it stays open.
    pub fn accept_plan(&mut self, cx: &mut Context<Self>) {
        let plan = self.asked().and_then(|asked| asked.plan.as_ref());
        if plan.is_none_or(|plan| plan.count() == 0) {
            return;
        }
        let asked = self.area_mut::<PlanState>().0.take();
        let Some((ids, plan)) = asked.and_then(|asked| Some((asked.ids, asked.plan?))) else {
            return;
        };
        // The number of ticked rows would go on counting what is done.
        self.forget_selection();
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
                        if !chosen.is_empty() {
                            session.carry_out(act, chosen.into(), cx);
                        }
                        if kept > 0 {
                            session.tell(plural("bulk.kept_since", kept), cx);
                        }
                    }
                    Err(error) => session.report(error),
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
