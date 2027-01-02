//! Puts an older copy of the cases in the place of what is here.

use chrono::{Local, Utc};
use gpui::{AppContext as _, Context};
use letter_work::{WentBack, WorkCopy, WorkSince};
use rust_i18n::t;

use super::{Asking, DataState};
use crate::{
    app::{dispatch::ActLost, triage::Errand},
    session::Session,
    shared::dates::DateLabel,
};

pub struct GoingBack {
    pub copy: WorkCopy,
    pub stage: BackStage,
}

pub enum BackStage {
    /// What is newer than the copy is being counted.
    Counting,
    Asking(WorkSince),
    Working,
    Failed(anyhow::Error),
}

impl Session {
    pub fn ask_to_go_back(&mut self, copy: WorkCopy, cx: &mut Context<Self>) {
        // Its draft may not be in the copy, or be another one there.
        if self.is_writing(cx) {
            return self.tell(t!("data.back.writing"), cx);
        }
        let (work, compared) = (self.services.work.clone(), copy.clone());
        let counting = cx.background_spawn(async move { work.done_since(&compared) });
        let state = self.area_mut::<DataState>();
        state.asking = Some(Asking::GoBack(GoingBack {
            copy,
            stage: BackStage::Counting,
        }));
        state.is_open = true;
        state.reading = Some(cx.spawn(async move |this, cx| {
            let counted = counting.await;
            this.update(cx, |session, cx| {
                let stage = counted.map_or_else(failed, BackStage::Asking);
                session.show_going_back(stage, cx);
            })
            .ok();
        }));
        cx.notify();
    }

    /// The user agreed. Nothing reaches a server or a file meanwhile.
    pub fn go_back_to_copy(&mut self, cx: &mut Context<Self>) {
        let Some(Asking::GoBack(asked)) = &mut self.area_mut::<DataState>().asking else {
            return;
        };
        if !matches!(&asked.stage, BackStage::Asking(since) if since.waiting == 0) {
            return;
        }
        let copy = asked.copy.clone();
        asked.stage = BackStage::Working;
        cx.notify();
        let accounts: Vec<_> = self.accounts.iter().map(|it| it.id.clone()).collect();
        for id in &accounts {
            self.stop_sync(id);
        }
        let services = self.services.clone();
        let taken = copy.taken;
        // Behind everything that the user did before.
        let act = self.services.dispatch.line.add(move || {
            let went = services
                .work
                .go_back(&copy, Local::now().date_naive(), Utc::now())?;
            if went == WentBack::Done {
                services.desk.learn_everything_again()?;
                services.dispatch.resume()?;
            }
            anyhow::Ok(went)
        });
        // Not kept in the state: the mailboxes have to go on in any case.
        cx.spawn(async move |this, cx| {
            let went = act.await.unwrap_or_else(|_| Err(ActLost.into()));
            this.update(cx, |session, cx| {
                session.start_sync(cx);
                match went {
                    Ok(WentBack::Done) => {
                        session.leave_data_sheet(cx);
                        session.follow_going_back(cx);
                        let day = DateLabel::new(taken).full();
                        session.inform(t!("data.back.done", day = day), cx);
                    }
                    Ok(WentBack::LettersWait(waiting)) => {
                        let since = WorkSince {
                            waiting,
                            ..WorkSince::default()
                        };
                        session.show_going_back(BackStage::Asking(since), cx);
                    }
                    Err(error) => session.show_going_back(failed(error), cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Everything on the screen came from the state before.
    fn follow_going_back(&mut self, cx: &mut Context<Self>) {
        self.forget_ways_back();
        self.load_health();
        self.send_for(Errand::WentBack);
        // They ask again whether what waited in the copy may go out, and the
        // outbox is read with them.
        self.renew_newsletters(cx);
        self.look_after(cx);
        self.reload(cx);
        self.reload_board(cx);
    }

    fn show_going_back(&mut self, stage: BackStage, cx: &mut Context<Self>) {
        if let Some(Asking::GoBack(asked)) = &mut self.area_mut::<DataState>().asking {
            asked.stage = stage;
            cx.notify();
        }
    }
}

fn failed(error: impl Into<anyhow::Error>) -> BackStage {
    let error = error.into();
    tracing::warn!(%error, "the data stays as it is");
    BackStage::Failed(error)
}
