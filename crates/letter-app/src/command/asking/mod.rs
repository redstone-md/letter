//! Goes on with a search on the servers, where mail may lie that is not here.
//! They are asked only when the user says so.

mod line;

use gpui::Context;
use letter_accounts::AccountId;
use letter_mail::{Chip, MailError, MessageSummary, SearchQuery, ServerAnswer, ServerSearchError};
use rust_i18n::t;

use super::chips::parse;
use crate::{
    app::server_search::ask_server,
    session::Session,
    shared::{errors::describe, phrase::colon},
};

pub use line::{asking_sign, button_label, server_line, server_words};

/// Mails that one account brings at first, and at most.
const FIRST: usize = 50;
const MOST: usize = 800;
/// So many times more come when the user asks again.
const GROWTH: usize = 4;

/// `Session::area::<Asking>()`. Only the newest question is kept.
#[derive(Default)]
struct Asking {
    text: String,
    answers: Vec<Answer>,
    /// Grows with every answer.
    version: usize,
}

struct Answer {
    account: AccountId,
    limit: usize,
    /// They stay while more is asked for.
    messages: Vec<MessageSummary>,
    reply: Reply,
}

enum Reply {
    Waiting,
    Found(ServerAnswer),
    NothingToAsk,
    /// In words, with the account.
    Failed(String),
}

impl Answer {
    fn has_more(&self) -> bool {
        self.limit < MOST && matches!(&self.reply, Reply::Found(answer) if answer.has_more)
    }

    fn has_failed(&self) -> bool {
        match &self.reply {
            Reply::Found(answer) => answer.failure.is_some(),
            Reply::Failed(_) => true,
            Reply::Waiting | Reply::NothingToAsk => false,
        }
    }
}

/// What another press would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    First,
    /// Those that failed are asked again.
    Again,
    /// Those that have more bring it.
    More,
}

impl Session {
    fn answers(&self, text: &str) -> &[Answer] {
        let asking = self.area::<Asking>();
        let asking = asking.filter(|asking| asking.text == text.trim());
        asking.map_or(&[], |asking| &asking.answers)
    }

    /// Changes whenever a server has answered.
    pub(super) fn server_version(&self) -> usize {
        self.area::<Asking>().map_or(0, |asking| asking.version)
    }

    /// What the servers named for this text, each account newest first.
    pub fn server_hits(&self, text: &str) -> Vec<MessageSummary> {
        let answers = self.answers(text).iter();
        answers.flat_map(|it| it.messages.clone()).collect()
    }

    /// `None` when the servers have nothing to add, or are being asked.
    pub(super) fn server_press(&self, text: &str) -> Option<Press> {
        let answers = self.answers(text);
        if answers.is_empty() {
            let (query, errors) = parse(text.trim(), self);
            let is_empty = query.words.is_empty() && query.chips.is_empty();
            return (!is_empty && errors.is_empty() && !self.accounts.is_empty())
                .then_some(Press::First);
        }
        if answers.iter().any(|it| matches!(it.reply, Reply::Waiting)) {
            return None;
        }
        let has_more = answers.iter().any(Answer::has_more);
        let has_failed = answers.iter().any(Answer::has_failed);
        let more = has_more.then_some(Press::More);
        more.or(has_failed.then_some(Press::Again))
    }

    /// Asks the servers of all accounts that the text means, beside each other.
    pub fn ask_servers(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(press) = self.server_press(text) else {
            return;
        };
        let text = text.trim();
        let query = parse(text, self).0;
        if press == Press::First {
            let accounts = self.accounts.iter().filter(|it| is_meant(&query, &it.id));
            let answers = accounts.map(|account| Answer {
                account: account.id.clone(),
                limit: FIRST,
                messages: Vec::new(),
                reply: Reply::Waiting,
            });
            let answers = answers.collect();
            let asking = self.area_mut::<Asking>();
            (asking.text, asking.answers) = (text.to_owned(), answers);
        }
        let mut questions = Vec::new();
        for answer in &mut self.area_mut::<Asking>().answers {
            let is_asked = match press {
                Press::First => true,
                Press::Again => answer.has_failed(),
                Press::More => answer.has_more(),
            };
            if press == Press::More && is_asked {
                answer.limit = (answer.limit * GROWTH).min(MOST);
            }
            if is_asked {
                answer.reply = Reply::Waiting;
                questions.push((answer.account.clone(), answer.limit));
            }
        }
        for (id, limit) in questions {
            let Some(account) = self.account(&id).cloned() else {
                self.take_reply(text, &id, Err(ServerSearchError::NothingToAsk), cx);
                continue;
            };
            let (services, query) = (self.services.clone(), query.clone());
            let work = async move { Ok(ask_server(&services, &account, &query, limit).await) };
            let text = text.to_owned();
            self.run(work, cx, move |session, answer, cx| {
                // Nothing came when the work was lost, which was reported.
                let answer = answer.unwrap_or(Err(MailError::Interrupted.into()));
                session.take_reply(&text, &id, answer, cx);
            });
        }
        cx.notify();
    }

    fn take_reply(
        &mut self,
        text: &str,
        id: &AccountId,
        answer: Result<ServerAnswer, ServerSearchError>,
        cx: &mut Context<Self>,
    ) {
        let name = self.address_of(id).to_owned();
        let asking = self.area_mut::<Asking>();
        if asking.text != text {
            return;
        }
        asking.version += 1;
        let Some(known) = asking.answers.iter_mut().find(|it| it.account == *id) else {
            return;
        };
        known.reply = match answer {
            Ok(mut answer) => {
                known.messages = std::mem::take(&mut answer.messages);
                Reply::Found(answer)
            }
            Err(ServerSearchError::NothingToAsk) => Reply::NothingToAsk,
            Err(error) => {
                tracing::warn!(%error, "a server could not be searched");
                Reply::Failed(failure_words(&name, error))
            }
        };
        if self.is_search() && self.mail.query.trim() == text {
            self.reload(cx);
        }
    }
}

fn failure_words(account: &str, error: ServerSearchError) -> String {
    match error {
        ServerSearchError::Mail(MailError::Connection { .. } | MailError::Timeout { .. }) => {
            t!("command.server.silent", account = account).into_owned()
        }
        ServerSearchError::Mail(error) => colon(account, describe(&error.into())),
        _ => colon(account, t!("command.server.unreadable_words")),
    }
}

fn is_meant(query: &SearchQuery, account: &AccountId) -> bool {
    let named = |chip: &Chip| matches!(chip, Chip::Account(_));
    let is_this = |chip: &Chip| matches!(chip, Chip::Account(id) if id == account);
    !query.chips.iter().any(named) || query.chips.iter().any(is_this)
}
