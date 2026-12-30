//! Everything that a key or a button of the window does, by its name.

use gpui::{Action, App, FocusHandle, Window};
use letter_core::fold;
use letter_mail::retyped;
use rust_i18n::t;

use super::key_names::key_name;
use crate::{
    areas,
    session::{Page, Session},
    shared::ui::IconName,
};

/// One line of the command field and of the list of keys.
pub struct Command {
    /// The key of its name, and of more words that find it.
    pub name: &'static str,
    pub terms: &'static str,
    pub symbol: IconName,
    pub group: Group,
    pub action: fn() -> Box<dyn Action>,
    /// Why it cannot run now, as the name of a text.
    pub hindrance: fn(&Session) -> Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Decide,
    Lists,
    Go,
    Program,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::Decide, Self::Lists, Self::Go, Self::Program];

    /// The key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Decide => "command.group.decide",
            Self::Lists => "command.group.lists",
            Self::Go => "command.group.go",
            Self::Program => "command.group.program",
        }
    }
}

pub fn always(_: &Session) -> Option<&'static str> {
    None
}

pub fn on_mail(session: &Session) -> Option<&'static str> {
    let is_missing = session.current_message().is_none() && !session.has_ticked();
    is_missing.then_some("command.needs.mail")
}

fn on_item(session: &Session) -> Option<&'static str> {
    let is_missing = session.current_item().is_none() && !session.has_ticked();
    is_missing.then_some("command.needs.item")
}

fn on_case(session: &Session) -> Option<&'static str> {
    let is_missing = if session.has_ticked() {
        !session.can_finish_ticked()
    } else {
        !session.can_finish()
    };
    is_missing.then_some("command.needs.case")
}

fn on_panel(session: &Session) -> Option<&'static str> {
    let item = session.current_item();
    let panel = item.and_then(|item| session.panel_of(&item));
    panel.is_none().then_some("command.needs.panel")
}

fn on_action(session: &Session) -> Option<&'static str> {
    (!session.can_undo()).then_some("command.needs.undo")
}

/// Where rows can be ticked.
pub fn on_list(session: &Session) -> Option<&'static str> {
    let is_here = session.page == Page::Mail && !session.is_messenger();
    let is_missing = !is_here || session.is_list_covered();
    is_missing.then_some("command.needs.list")
}

pub fn on_open_mail(session: &Session) -> Option<&'static str> {
    let is_missing = !session.page.is_ground() || !session.mail.is_reading;
    is_missing.then_some("command.needs.open_mail")
}

/// `Group: name, terms, symbol, action, hindrance;` for each command.
macro_rules! commands {
    ($($group:ident: $name:literal, $terms:literal, $symbol:ident, $action:path, $hindrance:path;)+) => {
        [$($crate::command::Command {
            name: $name,
            terms: concat!("command.terms.", $terms),
            symbol: $crate::shared::ui::IconName::$symbol,
            group: $crate::command::Group::$group,
            action: || Box::new($action),
            hindrance: $hindrance,
        }),+]
    };
}

pub(crate) use commands;

use crate::workspace;

static OF_WINDOW: [Command; 33] = commands! {
    Decide: "act.done", "done", Check, workspace::Done, on_case;
    Decide: "act.later", "later", Clock, workspace::Later, on_item;
    Decide: "act.needs_me", "needs_me", Inbox, workspace::NeedsMe, on_item;
    Decide: "act.stay_visible", "stay_visible", Eye, workspace::StayVisible, on_item;
    Decide: "command.do.spam", "spam", Spam, workspace::JudgeSpam, on_mail;
    Decide: "act.archive", "archive", Archive, workspace::Archive, on_mail;
    Decide: "act.delete", "delete", Trash, workspace::Delete, on_mail;
    Decide: "command.do.star", "star", Star, workspace::ToggleStar, on_mail;
    Decide: "command.do.reply", "reply", Reply, workspace::Reply, on_mail;
    Decide: "act.why", "why", Question, workspace::Why, on_item;
    Decide: "command.do.panel", "panel", ExternalLink, workspace::OpenPanel, on_panel;
    Decide: "act.undo", "undo", History, workspace::Undo, on_action;
    Lists: "command.do.next", "next", ChevronDown, workspace::Next, always;
    Lists: "command.do.previous", "previous", ChevronUp, workspace::Previous, always;
    Lists: "command.do.open", "open", Mail, workspace::OpenCurrent, on_item;
    Lists: "keys.top", "top", Rows, workspace::GoToTop, always;
    Lists: "command.do.back", "back", Back, workspace::Dismiss, always;
    Go: "view.now", "now", Inbox, workspace::ShowNow, always;
    Go: "view.mail", "mail", Mail, workspace::ShowMail, always;
    Go: "view.messenger", "messenger", Messages, workspace::ShowMessenger, always;
    Go: "place.unclear", "unclear", Info, workspace::ShowUnclear, always;
    Go: "place.later", "put_away", Clock, workspace::ShowLater, always;
    Go: "first_look.reopen", "first_look", Layers, workspace::ShowFirstLook, always;
    Go: "view.accounts", "accounts", Users, workspace::ShowAccounts, always;
    Go: "command.do.settings", "settings", Settings, workspace::ShowSettings, always;
    Program: "action.compose", "compose", Compose, workspace::Compose, always;
    Program: "command.do.find", "find", Search, super::OpenCommand, always;
    Program: "command.do.find_here", "find_here", Search, workspace::Search, always;
    Program: "command.do.copy", "copy", Copy, super::CopyFact, on_mail;
    Program: "command.do.synchronize", "synchronize", Refresh, workspace::Synchronize, always;
    Program: "command.do.sidebar", "sidebar", Panel, workspace::ToggleSidebar, always;
    Program: "command.do.keys", "keys", Key, super::ShowKeys, always;
    Program: "command.do.quit", "quit", Close, super::Quit, always;
};

/// Those of the window and those of every area.
pub fn all() -> impl Iterator<Item = &'static Command> {
    let areas = areas::ALL.iter().flat_map(|area| area.commands());
    OF_WINDOW.iter().chain(areas)
}

impl Command {
    pub fn label(&self) -> String {
        t!(self.name).into_owned()
    }

    /// How well it fits what was typed; the smallest number fits best. Each
    /// word begins a word of the command, also when another keyboard layout
    /// was on.
    pub fn fit(&self, typed: &str) -> Option<usize> {
        fit(typed, &self.label(), &t!(self.terms))
    }

    /// The key that runs it while `focus` has the keyboard.
    pub fn key_in(&self, focus: &FocusHandle, window: &Window) -> Option<String> {
        let keys = window.bindings_for_action_in((self.action)().as_ref(), focus);
        keys.last().map(key_name)
    }

    /// All of them, for the list of keys. Names of the same key on another
    /// keyboard layout are left out.
    pub fn keys_in(&self, focus: &FocusHandle, window: &Window) -> Vec<String> {
        let keys = window.bindings_for_action_in((self.action)().as_ref(), focus);
        let mut names: Vec<_> = keys.iter().map(key_name).collect();
        names.retain(|name| {
            let mut letters = name.chars().filter(|sign| sign.is_alphabetic());
            letters.all(|sign| sign.is_ascii())
        });
        names.dedup();
        names
    }

    pub fn run(&self, window: &mut Window, cx: &mut App) {
        window.dispatch_action((self.action)(), cx);
    }
}

/// See `Command::fit`. `terms` count less than the name.
pub fn fit(typed: &str, name: &str, terms: &str) -> Option<usize> {
    let ways = std::iter::once(typed.to_owned()).chain(retyped(typed));
    let (name, terms) = (fold(name), fold(terms));
    ways.enumerate().find_map(|(way, typed)| {
        let typed = fold(&typed);
        let begins = |text: &str, word: &str| {
            let mut words = text.split(|sign: char| !sign.is_alphanumeric());
            words.any(|known| known.starts_with(word))
        };
        let mut words = typed.split_whitespace().peekable();
        words.peek()?;
        let is_fit = words.all(|word| begins(&name, word) || begins(&terms, word));
        let first = typed.split_whitespace().next()?;
        let rank = if name.starts_with(typed.trim()) {
            0
        } else if begins(&name, first) {
            1
        } else {
            2
        };
        is_fit.then_some(way * 3 + rank)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn a_command_is_found_by_its_words_on_any_keyboard() {
        assert_eq!(fit("arch", "Archive", "store away"), Some(0));
        assert_eq!(fit("фкср", "Archive", "store away"), Some(3));
        assert!(fit("store", "Archive", "store away") > Some(0));
        assert_eq!(fit("удалит", "Удалить", ""), Some(0));
        assert!(fit("elfkbn", "Удалить", "").is_some());
        assert_eq!(fit("hive", "Archive", "store away"), None);
        assert_eq!(fit(" ", "Archive", "store away"), None);
    }

    #[test]
    fn every_command_has_a_name_of_its_own_in_both_languages() {
        for locale in ["en", "ru"] {
            let mut names = HashSet::new();
            for command in all() {
                let name = t!(command.name, locale = locale);
                assert!(!name.contains(command.name), "{} in {locale}", command.name);
                assert!(
                    names.insert((command.group.key(), name)),
                    "{} in {locale}",
                    command.name
                );
                let terms = t!(command.terms, locale = locale);
                assert!(!terms.contains("command."), "{}", command.terms);
            }
        }
    }
}
