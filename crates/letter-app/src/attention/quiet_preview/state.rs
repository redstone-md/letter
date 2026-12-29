//! What Q asks about, the agreement that follows, and its end.

use chrono::{DateTime, Utc};
use gpui::Context;
use letter_mail::MessageId;
use rust_i18n::t;

use crate::{
    app::triage::{Agreement, Consent},
    areas,
    session::Session,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    /// Mail like this one.
    MailLike(MessageId),
    EveryNewsletter,
}

impl About {
    /// The mail that the user pointed at.
    pub fn message(self) -> Option<MessageId> {
        match self {
            Self::MailLike(id) => Some(id),
            Self::EveryNewsletter => None,
        }
    }
}

/// `Session::area::<QuietState>()`.
#[derive(Default)]
pub struct QuietState {
    pub asking: Option<About>,
}

/// Why Q does nothing here, as the name of a text.
pub fn can_be_asked(session: &Session) -> Option<&'static str> {
    let is_missing = session.message_for_quiet().is_none() && !session.has_ticked();
    is_missing.then_some("command.needs.mail")
}

impl Session {
    /// Q: shows what would become quiet. Nothing is decided by it.
    pub fn ask_quiet_current(&mut self, cx: &mut Context<Self>) {
        if self.open_group(cx) {
            return;
        }
        let ticked = self.selected_messages();
        let id = match ticked[..] {
            _ if self.is_list_covered() => self.current_message(),
            [] => self.message_for_quiet(),
            [id] => Some(id),
            _ => return self.inform(t!("quiet.one_at_a_time"), cx),
        };
        if let Some(id) = id {
            self.ask_quiet(About::MailLike(id), cx);
        }
    }

    /// A line that stands for many mails has no current one, but is one kind.
    fn message_for_quiet(&self) -> Option<MessageId> {
        if let Some(asking) = &self.attention.asking {
            return self.message_of(asking.item()).or(self.current_message());
        }
        let of_group = areas::of(self.page).map(|area| area.current_group(self));
        let newest = of_group.and_then(|group| group.first().copied());
        newest.or_else(|| self.current_message())
    }

    pub fn ask_quiet(&mut self, about: About, cx: &mut Context<Self>) {
        self.attention.asking = None;
        self.area_mut::<QuietState>().asking = Some(about);
        cx.notify();
    }

    pub fn stop_asking_quiet(&mut self, cx: &mut Context<Self>) {
        self.area_mut::<QuietState>().asking = None;
        cx.notify();
    }

    /// Stores what the user agreed to, and says `words` only after that.
    pub fn agree_to_quiet(
        &mut self,
        consent: Consent,
        trial_until: Option<DateTime<Utc>>,
        words: String,
        undone: String,
        cx: &mut Context<Self>,
    ) {
        let desk = self.services.desk.clone();
        let groups = self.groups_after();
        let work = move |_: &_| {
            let id = desk.decisions.agree(&consent, trial_until)?;
            Ok((id, groups()))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let Some((id, groups)) = done else { return };
            session.show_groups_after(groups);
            session.keep_way_back(move |session, cx| {
                session.undo_decisions(vec![id], undone, cx);
                true
            });
            session.confirm(words, cx);
            session.reload(cx);
            session.reload_board(cx);
        });
    }

    /// Ends an agreement: its mail is in sight again, and what comes as well.
    pub fn stop_quiet(&mut self, agreement: Agreement, words: String, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let id = agreement.decision;
        let ended = agreement.clone();
        let groups = self.groups_after();
        let work = move |_: &_| {
            desk.decisions.undo_decision(id)?;
            Ok((desk.decisions.outlives(&ended)?, groups()))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let Some((still_quiet, groups)) = done else {
                return;
            };
            session.show_groups_after(groups);
            let words = if still_quiet {
                t!("quiet.bar.still_with_all").into_owned()
            } else {
                words
            };
            session.keep_way_back(move |session, cx| {
                session.agree_again(agreement, cx);
                true
            });
            session.confirm(words, cx);
            session.reload(cx);
            session.reload_board(cx);
        });
    }

    fn agree_again(&mut self, agreement: Agreement, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let groups = self.groups_after();
        let work = move |_: &_| {
            let Agreement {
                consent,
                trial_until,
                ..
            } = &agreement;
            desk.decisions.agree(consent, *trial_until)?;
            Ok(groups())
        };
        self.write_down(work, cx, |session, done, cx| {
            if let Some(groups) = done {
                session.show_groups_after(groups);
                session.inform(t!("quiet.bar.quiet_again"), cx);
            }
            session.reload(cx);
            session.reload_board(cx);
        });
    }
}
