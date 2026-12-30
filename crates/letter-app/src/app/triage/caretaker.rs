//! The background work on places and cases, one thing after another.

use std::{collections::VecDeque, time::Duration};

use chrono::{DateTime, Local, TimeDelta, Utc};
use letter_accounts::{Account, AccountId};
use letter_attention::RunLog;
use letter_mail::MessageId;
use letter_work::Recovery;
use tokio::{
    sync::mpsc,
    task::{JoinHandle, JoinSet},
    time::{Instant, MissedTickBehavior, interval, sleep},
};

use super::{
    Balance, Desk, Fault, Unexamined,
    crew::Crew,
    resting::Rest,
    walks::{Walk, Walks},
};

const MINUTE: Duration = Duration::from_secs(60);
/// The run log is written every minute, and a command may have needed another.
const UNNOTED: TimeDelta = TimeDelta::minutes(2);
/// The first look at everything lets the window be filled before.
const SETTLING: Duration = Duration::from_secs(10);
/// So many messages take a time that somebody notices.
const MANY: usize = 100;
const HOUR: Duration = Duration::from_secs(3600);
/// What several messages touch is judged once.
const GATHERING: Duration = Duration::from_millis(300);

/// Something that the caretaker shall look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Errand {
    /// More of an account was read; its history may be longer now.
    Synced(AccountId),
    /// The user chose something for an account that changes how its mail is
    /// judged, such as another address of his own.
    Changed(AccountId),
    /// Something was stored outside of synchronisation, such as sent mail.
    CatchUp,
    /// The cases are those of a copy that the user went back to.
    WentBack,
}

/// What the interface has to know of the background work.
#[derive(Debug)]
pub enum DeskEvent {
    /// Letter was not running since then.
    WasClosed(DateTime<Utc>),
    /// Places or cases changed, or put-away items came back.
    Changed,
    /// Something was learnt about the server of an account.
    Learnt(Box<Account>),
    /// The local mail was damaged and is empty now.
    MailLost,
    /// The cases were damaged and an older copy stands in their place. `None`
    /// when they cannot be opened any more.
    WorkDamaged(Option<Recovery>),
    /// So many mails were stored and could not be examined for minutes.
    Stalled(Unexamined),
    /// So many older mails are still judged again.
    Judging(usize),
    Balanced(Balance),
    Minute,
    Failed(Fault),
}

/// Catches up at the start, then keeps places, cases and copies in order.
pub struct Caretaker {
    pub(super) crew: Crew,
    errands: mpsc::UnboundedReceiver<Errand>,
    /// Errands that came and wait for their turn, each once.
    waiting: VecDeque<Errand>,
    /// `MINUTE`, except in tests.
    pub(super) minute: Duration,
    fetching: Option<JoinHandle<()>>,
    /// The long work that is done between everything else.
    pub(super) walks: Walks,
    /// More waits to be judged than one step does.
    is_behind: bool,
    pub(super) rest: Rest,
    /// The last message whose lost history was learnt again, until all is.
    pub(super) relearnt: Option<MessageId>,
    /// What `DeskEvent::Stalled` said last.
    told_stalled: Unexamined,
    pub(super) is_work_broken: bool,
    /// What `DeskEvent::Judging` said last.
    told_left: usize,
}

impl Caretaker {
    pub fn new(crew: Crew, errands: mpsc::UnboundedReceiver<Errand>) -> Self {
        Self {
            crew,
            errands,
            waiting: VecDeque::new(),
            minute: MINUTE,
            fetching: None,
            walks: Walks::default(),
            is_behind: false,
            rest: Rest::default(),
            relearnt: None,
            told_stalled: Unexamined::default(),
            is_work_broken: false,
            told_left: 0,
        }
    }

    /// Runs until the interface is gone.
    pub async fn run(mut self) {
        // Whatever takes long here, the run log must not say that Letter was
        // closed meanwhile. The task ends with the caretaker.
        let mut pulse = JoinSet::new();
        self.start().await;
        pulse.spawn(self.crew.clone().beat(self.minute));
        let mut minutes = interval(self.minute);
        minutes.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut next_check = Instant::now() + SETTLING;
        while !self.crew.events.is_closed() {
            let desk = self.crew.desk.clone();
            tokio::select! {
                // Judging again comes last and in small steps: what is learnt
                // about a server or read from it may spare it.
                biased;
                // Nothing here may take longer than a step: whatever was put
                // away comes back at its time, also during the first reading.
                // While history is read, errands come without a pause.
                _ = minutes.tick() => self.minute().await,
                errand = self.next_errand() => match errand {
                    Some(Errand::Synced(account)) => self.look_at(account).await,
                    Some(Errand::Changed(account)) => self.judge_anew(account).await,
                    Some(Errand::CatchUp) => self.walks.begin([Walk::Waiting]),
                    Some(Errand::WentBack) => self.learn_anew().await,
                    None => return,
                },
                () = desk.store.damaged() => self.mend().await,
                () = desk.work.damaged() => self.mend_work().await,
                () = desk.intake.stalled.wait() => self.try_again().await,
                () = tokio::time::sleep_until(next_check) => {
                    self.check().await;
                    next_check = Instant::now() + HOUR;
                }
                () = std::future::ready(()), if !self.walks.is_empty() => {
                    self.walk_on().await;
                }
                () = desk.affected.wait() => {
                    if !self.is_behind {
                        sleep(GATHERING).await;
                    }
                    self.settle_some().await;
                }
                () = std::future::ready(()), if self.relearnt.is_some() => {
                    self.relearn().await;
                }
            }
        }
    }

    /// An account that was read ten times meanwhile is looked at once.
    async fn next_errand(&mut self) -> Option<Errand> {
        if self.waiting.is_empty() {
            let first = self.errands.recv().await?;
            self.waiting.push_back(first);
        }
        while let Ok(further) = self.errands.try_recv() {
            if !self.waiting.contains(&further) {
                self.waiting.push_back(further);
            }
        }
        self.waiting.pop_front()
    }

    async fn start(&mut self) {
        let since = self
            .crew
            .blocking(|desk| Ok(desk.work.started(Utc::now())?))
            .await;
        if let Some(since) = since.flatten() {
            self.crew.tell(DeskEvent::WasClosed(since));
        }
        self.relearnt = self.crew.blocking(Desk::begin_relearning).await.flatten();
        self.crew.blocking(Desk::credit_the_rest).await;
        self.put_back_kept().await;
        self.bring_due().await;
        if let Some(since) = since.flatten() {
            let since = since - UNNOTED;
            self.crew
                .blocking(move |desk| desk.decisions.follow_since(since))
                .await;
        }
        self.walks.begin([Walk::Waiting, Walk::Outdated]);
    }

    /// Judges a few of the messages that wait for it.
    pub(super) async fn settle_some(&mut self) {
        let handled = self.crew.blocking(|desk| desk.repair.settle_some()).await;
        self.is_behind = !self.crew.desk.affected.is_idle();
        self.tell_left();
        if self.crew.desk.affected.is_empty() {
            self.crew.blocking(Desk::all_credited).await;
        }
        if handled.is_some_and(|count| count > 0) {
            self.crew.tell(DeskEvent::Changed);
        }
    }

    /// How much old mail is left to judge again. Few messages are not worth a
    /// word.
    fn tell_left(&mut self) {
        let left = match self.crew.desk.affected.ready() {
            left if left >= MANY => left,
            _ => 0,
        };
        if left != self.told_left {
            self.told_left = left;
            self.crew.tell(DeskEvent::Judging(left));
        }
    }

    /// Examines what failed before.
    async fn try_again(&mut self) {
        let was_examined = self.crew.blocking(|desk| desk.try_again()).await;
        if was_examined == Some(true) {
            self.crew.tell(DeskEvent::Changed);
        }
        let stalled = self.crew.desk.intake.stalled.overdue();
        if stalled != self.told_stalled {
            self.told_stalled = stalled;
            self.crew.tell(DeskEvent::Stalled(stalled));
        }
    }

    async fn minute(&mut self) {
        self.bring_due().await;
        self.crew.blocking(|desk| desk.repair.press_demands()).await;
        // It may have failed for want of room.
        self.mend().await;
        self.mend_work().await;
        self.rest().await;
        self.crew
            .blocking(|desk| desk.troubles.look(Utc::now()))
            .await;
        self.crew.tell(DeskEvent::Minute);
    }

    async fn bring_due(&self) {
        let items = self
            .crew
            .blocking(|desk| Ok(desk.comeback.bring_due(Utc::now())?))
            .await;
        if items.is_some_and(|items| !items.is_empty()) {
            // What came back is judged by the next step.
            self.crew.tell(DeskEvent::Changed);
        }
    }

    pub(super) async fn check(&mut self) {
        self.walks.begin([Walk::Waiting, Walk::Balance]);
        self.crew
            .blocking(|desk| {
                desk.work.copy_daily(Local::now().date_naive())?;
                let keeper = desk.intake.keeper();
                keeper.release_settled(Utc::now())?;
                Ok(keeper.clean_up(Utc::now())?)
            })
            .await;
        self.crew.copy_to_folder().await;
        // Servers may let us wait for minutes, and mail must not.
        if self.fetching.as_ref().is_none_or(JoinHandle::is_finished) {
            let crew = self.crew.clone();
            self.fetching = Some(tokio::spawn(async move { crew.fetch_copies().await }));
        }
    }
}
