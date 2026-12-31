//! What the setting up shows of the mailboxes of other programs.

use gpui::{App, Context};
use letter_accounts::{Account, AccountId, Passwords, SignIn};
use letter_mail::FailureKind;

use super::{
    import_candidate::Candidate,
    import_list::{ImportList, Search, Secrets},
};
use crate::session::Session;

/// How far one mailbox is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Nothing was tried. The flag says whether its password comes along.
    Open(bool),
    /// It was in Letter before.
    Known,
    Queued,
    Checking,
    Connected,
    NeedsPassword,
    /// Its service asks for the password on its own page.
    NeedsBrowser,
    Refused,
    /// The server gave no answer, or not one that says anything of a password.
    Silent,
}

impl Move {
    pub fn is_over(self) -> bool {
        !matches!(self, Self::Queued | Self::Checking)
    }

    pub fn needs_user(self) -> bool {
        matches!(
            self,
            Self::NeedsPassword | Self::NeedsBrowser | Self::Refused | Self::Silent
        )
    }
}

/// One mailbox of another program.
pub struct Found<'a> {
    pub account: &'a Account,
    pub source: &'static str,
    pub is_chosen: bool,
    pub state: Move,
    pub service: SignIn,
    /// Why nobody came back from the page of the service.
    pub fault: Option<&'a str>,
}

impl ImportList {
    pub fn is_searching(&self) -> bool {
        self.search == Search::Running
    }

    pub fn was_searched(&self) -> bool {
        self.search != Search::NotAsked
    }

    pub fn is_reading_passwords(&self) -> bool {
        self.secrets == Secrets::Reading
    }

    /// Programs with mailboxes, those whose passwords come along first.
    pub fn programs(&self) -> Vec<&'static str> {
        let gives = |source: &&str| {
            let mut candidates = self.candidates.iter();
            candidates.any(|it| it.source == *source && it.has_password)
        };
        let mut sources = self.sources.clone();
        sources.retain(|source| self.candidates.iter().any(|it| it.source == *source));
        sources.sort_by_key(|source| !gives(source));
        sources
    }

    pub fn brings_passwords(&self) -> bool {
        self.candidates.iter().any(|it| it.has_password)
    }

    pub fn found(&self, cx: &App) -> Vec<Found<'_>> {
        let session = self.session.read(cx);
        let each = self.candidates.iter();
        each.map(|known| Found {
            account: &known.account,
            source: known.source,
            is_chosen: known.is_chosen,
            state: self.state_of(known, session, cx),
            service: known.service,
            fault: self.browser_fault(known),
        })
        .collect()
    }

    fn browser_fault<'a>(&self, known: &'a Candidate) -> Option<&'a str> {
        let fault = known.fault.as_ref()?;
        (!known.service.is_password()).then_some(fault.words.as_str())
    }

    fn state_of(&self, known: &Candidate, session: &Session, cx: &App) -> Move {
        if known.is_checking {
            return Move::Checking;
        }
        if known.is_queued || self.waiting.contains(&known.account.id) {
            return Move::Queued;
        }
        if Self::is_signed_in(known, session) {
            return if known.came_over {
                Move::Connected
            } else {
                Move::Known
            };
        }
        let is_open = self.secrets == Secrets::Done || known.fault.is_some();
        if is_open && !known.service.is_password() && self.is_registered(known.service, cx) {
            return Move::NeedsBrowser;
        }
        match &known.fault {
            Some(fault) if fault.is_login => Move::Refused,
            Some(fault) if fault.kind == Some(FailureKind::KeyStore) => Move::NeedsPassword,
            Some(_) => Move::Silent,
            None => match self.secrets {
                Secrets::NotTried => Move::Open(known.has_password),
                Secrets::Reading => Move::Queued,
                Secrets::Done => Move::NeedsPassword,
            },
        }
    }

    pub fn choose(&mut self, id: &AccountId, is_chosen: bool, cx: &mut Context<Self>) {
        if let Some(known) = self.candidates.iter_mut().find(|it| it.account.id == *id) {
            known.is_chosen = is_chosen;
        }
        cx.notify();
    }

    /// The primary password opened nothing and can be typed again.
    pub fn is_primary_wrong(&self) -> bool {
        self.is_primary_wrong
    }

    /// What another program had saved for a mailbox, for the form.
    pub fn brought(&self, id: &AccountId) -> Option<Passwords> {
        let mut candidates = self.candidates.iter();
        let known = candidates.find(|it| it.account.id == *id)?;
        let is_refused = known.refused.is_some();
        known.brought.clone().filter(|_| !is_refused)
    }

    /// Asks the servers again that gave no answer. A refused password would
    /// only be refused once more.
    pub fn try_silent(&mut self, cx: &mut Context<Self>) {
        let is_silent = |it: &&Candidate| it.fault.as_ref().is_some_and(|fault| !fault.is_login);
        let silent = self.open(cx).filter(is_silent);
        let silent = silent.map(|it| it.account.id.clone()).collect();
        self.connect_those(silent, cx);
    }

    pub fn stop_moving(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
    }

    /// Mailboxes without a sign-in stay in the list and say what they lack.
    pub fn keep_the_rest(&mut self, cx: &mut Context<Self>) {
        self.keep_rest(cx);
    }

    /// A mailbox of this list was connected with a password typed elsewhere.
    pub fn note_connected(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        if let Some(known) = self.candidates.iter_mut().find(|it| it.account.id == *id) {
            known.came_over = true;
            known.fault = None;
        }
        cx.notify();
    }
}
