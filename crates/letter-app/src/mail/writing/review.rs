//! What is worth a look before a letter leaves: one line each above "Send",
//! never a window.

use std::{collections::HashSet, time::Duration};

use gpui::{App, Context, Entity, EventEmitter, Task, Window, div, prelude::*};
use rust_i18n::t;

use crate::{
    attention::TextLink,
    session::{
        Session,
        writing::{
            Letter,
            checks::{Concern, Surroundings, concerns},
        },
    },
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, icon},
    },
};

/// Nobody wants to be corrected in the middle of a word.
const PAUSE: Duration = Duration::from_millis(600);

/// What the editor does about a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remedy {
    Attach,
    /// Everybody but the user sees only themselves.
    HideRecipients,
    Replace {
        address: String,
        by: String,
    },
    WriteAs(String),
}

pub struct Review {
    session: Entity<Session>,
    pub around: Surroundings,
    /// On screen now.
    found: Vec<Concern>,
    /// "Fine so" was said to them.
    settled: HashSet<Concern>,
    /// See `Concern::MayHaveArrived`.
    is_doubted: bool,
    looking: Task<()>,
}

impl EventEmitter<Remedy> for Review {}

impl Review {
    pub fn new(session: Entity<Session>) -> Self {
        Self {
            session,
            around: Surroundings::default(),
            found: Vec::new(),
            settled: HashSet::new(),
            is_doubted: false,
            looking: Task::ready(()),
        }
    }

    /// Another letter is on screen.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.around = Surroundings::default();
        self.found.clear();
        self.settled.clear();
        self.is_doubted = false;
        self.looking = Task::ready(());
        cx.notify();
    }

    /// The letter on screen was sent before, and the server never said whether
    /// it took it.
    pub fn doubt(&mut self, cx: &mut Context<Self>) {
        self.is_doubted = true;
        self.show(self.found.clone(), cx);
    }

    pub fn has_lines(&self) -> bool {
        !self.found.is_empty()
    }

    /// The user may send in spite of all that is said.
    pub fn may_be_passed(&self) -> bool {
        self.has_lines() && !self.found.iter().any(Concern::is_blocking)
    }

    fn known_people(&self, cx: &App) -> Vec<String> {
        let people = self.session.read(cx).writing.people.iter();
        let written = people.filter(|person| person.written_from.is_some());
        written.map(|person| person.email.clone()).collect()
    }

    /// Looks at the letter once the user pauses.
    pub fn look(&mut self, letter: Letter, sender: String, cx: &mut Context<Self>) {
        let (around, known) = (self.around.clone(), self.known_people(cx));
        self.looking = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let look = cx.background_spawn(async move {
                concerns(&letter, &sender, &around, known.iter().map(String::as_str))
            });
            let mut found = look.await;
            // An empty subject and half an address are no faults while the
            // letter is written.
            found.retain(|it| !matches!(it, Concern::NoSubject | Concern::Broken(_)));
            this.update(cx, |this, cx| this.show(found, cx)).ok();
        });
    }

    fn show(&mut self, mut found: Vec<Concern>, cx: &mut Context<Self>) {
        if self.is_doubted && !found.contains(&Concern::MayHaveArrived) {
            found.insert(0, Concern::MayHaveArrived);
        }
        found.retain(|concern| concern.is_blocking() || !self.settled.contains(concern));
        if self.found != found {
            self.found = found;
            cx.notify();
        }
    }

    /// Whether the letter may leave. What the user has not seen yet comes on
    /// screen first; pressing "Send" once more settles it.
    pub fn lets_go(&mut self, letter: &Letter, sender: &str, cx: &mut Context<Self>) -> bool {
        self.looking = Task::ready(());
        let known = self.known_people(cx);
        let known = known.iter().map(String::as_str);
        let seen = std::mem::take(&mut self.found);
        self.show(concerns(letter, sender, &self.around, known), cx);
        cx.notify();
        let mut open = self.found.iter();
        open.all(|concern| !concern.is_blocking() && seen.contains(concern))
    }

    fn remedy(concern: &Concern) -> Option<(String, Remedy)> {
        let (label, remedy) = match concern {
            Concern::NoFile(_) => (t!("attachment.attach"), Remedy::Attach),
            Concern::ManySeen(_) => (t!("compose.check.hide"), Remedy::HideRecipients),
            Concern::LikeKnown { address, known } => (
                t!("compose.check.take", address = known),
                Remedy::Replace {
                    address: address.clone(),
                    by: known.clone(),
                },
            ),
            Concern::OtherSender { usual, .. } => (
                t!("compose.check.write_as", address = usual),
                Remedy::WriteAs(usual.clone()),
            ),
            _ => return None,
        };
        Some((label.into_owned(), remedy))
    }

    fn line(&self, index: usize, concern: &Concern, cx: &Context<Self>) -> gpui::Div {
        let palette = Palette::of(cx);
        let color = if concern.is_blocking() {
            palette.signal
        } else {
            palette.text
        };
        let remedy = Self::remedy(concern).map(|(label, remedy)| {
            Button::new(("remedy", index), label)
                .small()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _done = this.found.remove(index);
                    cx.emit(remedy.clone());
                    cx.notify();
                }))
        });
        let settled = concern.clone();
        let settle = (!concern.is_blocking()).then(|| {
            TextLink::new(
                ("fine-so", index),
                t!("compose.check.fine"),
                cx.listener(move |this, _, _, cx| {
                    this.settled.insert(settled.clone());
                    this.found.retain(|concern| *concern != settled);
                    cx.notify();
                }),
            )
        });
        div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(icon(IconName::Warning, dp(16.), palette.signal))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(color)
                    .child(words(concern)),
            )
            .children(remedy)
            .children(settle)
    }
}

fn words(concern: &Concern) -> String {
    match concern {
        Concern::Broken(address) => t!("compose.check.broken", address = address),
        Concern::NotRead(files) => t!("compose.check.not_read", files = files.join(", ")),
        Concern::OpenBlank(Some(question)) => t!("replies.open_blank", question = question),
        Concern::OpenBlank(None) => t!("replies.open_name"),
        Concern::MayHaveArrived => t!("compose.check.may_have_arrived"),
        Concern::NoFile(word) => t!("compose.check.no_file", word = word),
        Concern::NoSubject => t!("compose.check.no_subject"),
        Concern::LikeKnown { address, known } => {
            t!("compose.check.like_known", address = address, known = known)
        }
        Concern::Outside(address) => t!("compose.check.outside", address = address),
        Concern::OtherSender { address, usual } => {
            t!(
                "compose.check.other_sender",
                address = address,
                usual = usual
            )
        }
        Concern::OtherAccount(number) => t!("compose.check.other_account", number = number),
        Concern::OtherDomain { domain, known } => {
            t!("compose.check.other_domain", domain = domain, known = known)
        }
        Concern::ManySeen(count) => t!("compose.check.many_seen", count = count),
    }
    .into_owned()
}

impl Render for Review {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines = self.found.iter().enumerate();
        let lines: Vec<_> = lines.map(|(index, it)| self.line(index, it, cx)).collect();
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .type_body()
            .children(lines)
    }
}
