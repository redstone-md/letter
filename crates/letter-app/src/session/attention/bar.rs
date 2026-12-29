//! What the bar says after a command: how far it reached.

use gpui::Context;
use letter_attention::{ReturnItem, Target};
use rust_i18n::t;

use super::super::{Offer, Session};
use crate::{
    app::triage::{Command, Receipt, Wait},
    shared::{dates::DateLabel, phrase::colon, plural::plural},
};

impl Session {
    /// Names what was reached. `who` is the other side, as the row called it.
    pub(super) fn announce_command(
        &mut self,
        receipt: &Receipt,
        who: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        self.confirm(words(receipt, who), cx);
        let offer = match (&receipt.command, &receipt.item) {
            (Command::Done, ReturnItem::Case(case)) => Some(Offer::Remind(*case)),
            (Command::NeedsMe, item) => Some(Offer::AlwaysForward(item.clone())),
            _ => None,
        };
        self.offer(offer);
    }
}

fn words(receipt: &Receipt, who: Option<&str>) -> String {
    let alike = receipt.alike as u64;
    let widest = receipt
        .reach
        .last()
        .filter(|target| !matches!(target, Target::Mail(_) | Target::Case(_)));
    match &receipt.command {
        Command::Done => match &receipt.item {
            ReturnItem::Mail(_) if alike > 0 => plural("bar.done_group", alike),
            ReturnItem::Mail(_) => t!("bar.done_mail").into_owned(),
            ReturnItem::Case(_) => t!("bar.done").into_owned(),
        },
        Command::Later(wait) => wait_words(wait),
        Command::NeedsMe => t!("bar.now_a_case").into_owned(),
        Command::AlwaysForward => match widest {
            Some(_) => plural("bar.always", alike),
            None => t!("bar.always_not").into_owned(),
        },
        Command::NotACase => match widest {
            Some(_) => plural("bar.no_case", alike),
            None => t!("bar.no_case_one").into_owned(),
        },
        Command::StayVisible => visible_words(widest, alike),
        Command::Spam => spam_words(widest, who),
        Command::NotSpam => t!("bar.not_spam").into_owned(),
        Command::ChangeDate(at) => {
            let date = DateLabel::new(*at).moment();
            t!("bar.date", date = date).into_owned()
        }
    }
}

/// What came back when the command was taken back.
pub(super) fn undone_words(receipt: &Receipt, who: Option<&str>) -> String {
    let topic = match &receipt.command {
        Command::Done => match &receipt.item {
            ReturnItem::Mail(_) => "mail",
            ReturnItem::Case(_) => "case",
        },
        Command::Later(_) => "later",
        Command::NeedsMe | Command::AlwaysForward => "needs_me",
        Command::NotACase => "case",
        Command::StayVisible => "visible",
        Command::Spam => "spam",
        Command::NotSpam => "not_spam",
        Command::ChangeDate(_) => "date",
    };
    let words = t!(format!("bar.undone.{topic}"));
    match who {
        Some(who) => colon(words, who),
        None => words.into_owned(),
    }
}

fn visible_words(widest: Option<&Target>, alike: u64) -> String {
    match widest {
        Some(Target::Sender(address)) => t!("bar.visible_sender", who = address).into_owned(),
        Some(_) => plural("bar.visible", alike),
        None => t!("bar.visible_one").into_owned(),
    }
}

fn spam_words(widest: Option<&Target>, who: Option<&str>) -> String {
    match widest {
        Some(Target::Sender(address)) => t!("bar.spam_sender", who = address).into_owned(),
        Some(Target::Domain(domain)) => t!("bar.spam_domain", who = domain).into_owned(),
        Some(_) => match who {
            Some(who) => t!("bar.spam_text", who = who).into_owned(),
            None => t!("bar.spam_text_only").into_owned(),
        },
        None => t!("bar.spam_one").into_owned(),
    }
}

/// "Back Monday, 09:00, or when they answer."
fn wait_words(wait: &Wait) -> String {
    let date = DateLabel::new(wait.until).return_words();
    if wait.until_answer {
        t!("bar.back_or_answer", date = date).into_owned()
    } else {
        t!("bar.back", date = date).into_owned()
    }
}
