//! The decisions about an item: as buttons with words where one item stands
//! alone, as icons in a row. The keys do the same.

use gpui::{AnyElement, App, ClickEvent, Context, Entity, SharedString, Window, prelude::*};
use letter_attention::ReturnItem;
use rust_i18n::t;

use crate::{
    session::{Session, attention_state::Asking},
    shared::ui::{Button, IconButton, IconName},
};

/// What can be decided about a mail or a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Done,
    /// Done for a mail that was unclear: read, and it asks for nothing.
    Clear,
    Later,
    NeedsMe,
    StayVisible,
    /// Asks first what would become quiet.
    Quiet,
    Spam,
}

impl Decision {
    pub fn label(self) -> SharedString {
        let key = match self {
            Self::Done => "act.done",
            Self::Clear => "act.clear",
            Self::Later => "act.later",
            Self::NeedsMe => "act.needs_me",
            Self::StayVisible => "act.stay_visible",
            Self::Quiet => "act.quiet",
            Self::Spam => "act.spam",
        };
        t!(key).into_owned().into()
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Done | Self::Clear => "D",
            Self::Later => "L",
            Self::NeedsMe => "N",
            Self::StayVisible => "S",
            Self::Quiet => "Q",
            Self::Spam => "B",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Done | Self::Clear => IconName::Check,
            Self::Later => IconName::Clock,
            Self::NeedsMe => IconName::Bookmark,
            Self::StayVisible => IconName::Eye,
            Self::Quiet => IconName::Bell,
            Self::Spam => IconName::Spam,
        }
    }

    pub fn carry_out(self, session: &mut Session, cx: &mut Context<Session>) {
        match self {
            Self::Done | Self::Clear => session.finish_current(cx),
            Self::Later => session.ask_about_current(Asking::UntilWhen, cx),
            Self::NeedsMe => session.raise_current(cx),
            Self::StayVisible => session.keep_current_visible(cx),
            Self::Quiet => session.ask_quiet_current(cx),
            Self::Spam => session.judge_current(cx),
        }
    }

    /// The same for a row that may not be the current one yet.
    fn on(
        self,
        session: &Entity<Session>,
        item: &ReturnItem,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let (session, item) = (session.clone(), item.clone());
        move |_, _, cx| {
            // The row below would open.
            cx.stop_propagation();
            session.update(cx, |session, cx| {
                session.focus_item(item.clone(), cx);
                self.carry_out(session, cx);
            });
        }
    }

    pub fn button(self, session: &Entity<Session>, item: &ReturnItem) -> Button {
        Button::new(self.key(), self.label())
            .key(self.key())
            .on_click(self.on(session, item))
    }

    pub fn icon_button(self, session: &Entity<Session>, item: &ReturnItem) -> AnyElement {
        IconButton::new(self.key(), self.icon(), self.label())
            .key(self.key())
            .outlined()
            .on_click(self.on(session, item))
            .into_any_element()
    }
}
