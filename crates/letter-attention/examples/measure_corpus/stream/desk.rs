//! The mailboxes of one user on the real store, handled in the order that the
//! intake of the program follows.

use std::{
    collections::{BTreeSet, HashMap},
    env, fs,
    sync::Arc,
};

use chrono::{DateTime, Utc};
use letter_attention::{
    AlertBook, AlertState, CaseChange, CaseState, Evidence, Facts, History, Ledger, MessageKey,
    Place, Placement, SenderCheck, SmallReader, Triage, WordRules,
};
use letter_work::WorkStore;

use super::{Fault, board::Board, letter::Letter, post::Post, voice};

/// Judging a mail may touch others; the program stops after as many rounds.
const MOST_ROUNDS: usize = 50;

/// The second reader when `LETTER_READER` names its numbers, or is `own` for
/// those of the program.
fn reader() -> Result<Option<Arc<SmallReader>>, Fault> {
    let Some(name) = env::var_os("LETTER_READER") else {
        return Ok(None);
    };
    Ok(Some(Arc::new(if name == "own" {
        SmallReader::new()
    } else {
        SmallReader::from_bytes(fs::read(name)?.leak())?
    })))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    New,
    /// Read when the mailbox was added.
    History,
    /// Something it depends on has changed.
    Again,
}

/// What a mail did to the cases when it came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseNews {
    None,
    Opened,
    BroughtBack,
    Joined,
}

/// A mail that came, as it stands now.
pub struct Mail {
    pub letter: Letter,
    pub evidence: Evidence,
    pub facts: Facts,
    pub placement: Placement,
    pub news: CaseNews,
    pub voice: voice::Voice,
}

pub struct Desk {
    pub work: Arc<WorkStore>,
    pub mails: Vec<Mail>,
    pub board: Board,
    triage: Triage,
    post: Post,
    known: HashMap<MessageKey, usize>,
    affected: BTreeSet<usize>,
}

impl Desk {
    pub fn new(
        words: Arc<WordRules>,
        accounts: Vec<String>,
        read_back_to: DateTime<Utc>,
    ) -> Result<Self, Fault> {
        let work = Arc::new(WorkStore::in_memory()?);
        let senders = Arc::new(SenderCheck::new(work.clone()));
        let post = Post::new(accounts);
        for account in post.accounts() {
            work.set_read_back_to(&account, read_back_to)?;
        }
        let mut triage = Triage::new(words, senders, work.clone(), work.clone());
        if let Some(reader) = reader()? {
            triage = triage.with_second_opinion(reader);
        }
        Ok(Self {
            triage,
            work,
            mails: Vec::new(),
            board: Board::default(),
            post,
            known: HashMap::new(),
            affected: BTreeSet::new(),
        })
    }

    /// Takes a mail in and judges again whatever it touches. Returns its
    /// number.
    pub fn deliver(&mut self, letter: Letter, origin: Origin) -> Result<usize, Fault> {
        let at = self.mails.len();
        let mut evidence = self.post.evidence(&letter, at)?;
        evidence.thread = self.post.thread(at, &evidence, &self.mails);
        self.known.insert(evidence.key.clone(), at);
        let (facts, placement) = self.judge(&evidence)?;
        self.mails.push(Mail {
            letter,
            evidence,
            facts,
            placement,
            news: CaseNews::None,
            voice: voice::Voice::Silent,
        });
        let now = self.mails[at].letter.at;
        self.mails[at].news = self.follow(at, origin, now)?;
        self.settle(now)?;
        Ok(at)
    }

    /// Judges these again, and what depends on them.
    pub fn judge_again(
        &mut self,
        keys: impl IntoIterator<Item = MessageKey>,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        self.affect(keys);
        self.settle(now)
    }

    pub fn number(&self, key: &MessageKey) -> Option<usize> {
        self.known.get(key).copied()
    }

    pub fn is_open(&self, at: usize) -> bool {
        let place = self.mails[at].placement.place;
        !self.mails[at].letter.is_outgoing && matches!(place, Place::NeedsMe | Place::Unclear)
    }

    fn judge(&self, evidence: &Evidence) -> Result<(Facts, Placement), Fault> {
        let facts = self.triage.read(evidence)?;
        let placement = self.triage.place(evidence, &facts)?;
        Ok((facts, placement))
    }

    fn settle(&mut self, now: DateTime<Utc>) -> Result<(), Fault> {
        for _ in 0..MOST_ROUNDS {
            let round = std::mem::take(&mut self.affected);
            if round.is_empty() {
                return Ok(());
            }
            for at in round {
                let evidence = &self.mails[at].evidence;
                let thread = self.post.thread(at, evidence, &self.mails);
                self.mails[at].evidence.thread = thread;
                let (facts, placement) = self.judge(&self.mails[at].evidence)?;
                (self.mails[at].facts, self.mails[at].placement) = (facts, placement);
                self.follow(at, Origin::Again, now)?;
            }
        }
        Err("mails touch each other without an end".into())
    }

    /// Writes down what follows from the judgement: history, case, alert, row.
    fn follow(&mut self, at: usize, origin: Origin, now: DateTime<Utc>) -> Result<CaseNews, Fault> {
        let mail = &self.mails[at];
        let (evidence, placement) = (&mail.evidence, &mail.placement);
        let key = evidence.key.clone();
        let observation = self.triage.observation(evidence, &mail.facts);
        let mut touched = self.work.record(&observation)?.affected;
        let before = match &placement.case {
            CaseChange::Update { case, .. } => self.work.case(*case)?,
            CaseChange::Open(_) | CaseChange::None => self.work.case_of(&key)?,
        };
        let id = self
            .work
            .apply(&key, evidence.seen_from(), &placement.case)?;
        let after = id.map(|id| self.work.case(id)).transpose()?.flatten();
        let former = before.map(|case| case.state);
        let news = match (former, &after) {
            (_, None) => CaseNews::None,
            (None, Some(_)) => CaseNews::Opened,
            (Some(CaseState::Done | CaseState::Later), Some(case))
                if case.state == CaseState::NeedsMe =>
            {
                CaseNews::BroughtBack
            }
            _ => CaseNews::Joined,
        };
        if let Some(case) = &after {
            if case.state != CaseState::NeedsMe {
                for alert in self.work.of_case(case.id)? {
                    if alert.state == AlertState::Due {
                        self.work.dropped(alert.id)?;
                    }
                }
            }
            if former.is_some_and(|former| former != case.state) {
                touched.extend(case.messages.iter().filter(|other| **other != key).cloned());
            }
        }
        if mail.letter.is_outgoing {
            // An answer changes what the mail before it still asks for.
            touched.extend(evidence.thread.members.iter().cloned());
        } else if let Some(wish) = placement.alert.clone() {
            let voice = voice::raise(&self.work, wish, after.as_ref(), origin, now)?;
            if origin == Origin::New {
                self.mails[at].voice = voice;
            }
        }
        self.board.follow(at, &self.mails[at], self.is_open(at));
        self.affect(touched);
        Ok(news)
    }

    fn affect(&mut self, keys: impl IntoIterator<Item = MessageKey>) {
        let numbers = keys.into_iter().filter_map(|key| {
            let at = self.known.get(&key).copied()?;
            (!self.mails[at].letter.is_outgoing).then_some(at)
        });
        self.affected.extend(numbers.collect::<Vec<_>>());
    }
}
