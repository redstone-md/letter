use gpui::{AnyElement, AnyView, App, Div, Entity, Stateful, Window, div, prelude::*};
use letter_mail::AccountState;

use super::doing_words::{Said, words_after, words_of};
use crate::{
    accounts::{Remedy, account_stamp},
    bulk::{again_button, pause_button},
    session::{
        Mailbox, Session,
        doing::{Kind, Standing, Work, doing},
    },
    shared::{
        palette::Palette,
        ui::{IconName, ProgressBar, TOOLTIP_DELAY, Tooltip, TypeScale, dp, icon},
    },
};

/// Two lines and a bar, also without the bar.
pub(super) const ROW: f32 = 56.;
const MARK: f32 = 22.;

/// One work in the panel.
pub(super) struct Row {
    work: Work,
    said: Said,
    is_over: bool,
}

impl Row {
    pub fn new(session: &Session, work: Work) -> Self {
        Self {
            said: words_of(session, &work),
            work,
            is_over: false,
        }
    }

    /// Takes what there is to say about it now out of `works`. What is not
    /// there any more is over.
    pub fn renew(&mut self, session: &Session, works: &mut Vec<Work>) {
        if let Some(at) = works.iter().position(|it| it.is_same(&self.work)) {
            *self = Self::new(session, works.remove(at));
        } else {
            self.said = words_after(session, &self.work, &self.said);
            self.is_over = true;
        }
    }

    /// Whether it came to its end. A download can be stopped or fail as well, and
    /// a check beside it would say that all of it is here.
    fn is_done(&self, session: &Session) -> bool {
        let Work { done, total, .. } = self.work;
        // One that is asked again later was not read either.
        let answers = |mailbox: &Mailbox| {
            use AccountState::{NotRead, Waiting};
            !matches!(mailbox.state, NotRead { .. } | Waiting { .. })
        };
        match (self.work.kind, &self.work.account) {
            (_, Some(id)) => session.health.mailbox(id).is_some_and(answers),
            (Kind::Check, None) => session.health.mailboxes.values().all(answers),
            (Kind::Language, None) => total > 0 && done == total,
            (Kind::Update, None) => session.updates.ready.is_some(),
            _ => true,
        }
    }

    /// The one thing that helps it on.
    fn button(&self, session: &Entity<Session>, cx: &App) -> Option<AnyElement> {
        let (state, work) = (session.read(cx), &self.work);
        match (work.kind, &work.account) {
            (Kind::Check, Some(id)) => {
                let (account, mailbox) = (state.account(id)?, state.health.mailbox(id)?);
                let remedy = Remedy::of(session, account, &mailbox.state);
                Some(remedy.icon_button().into_any_element())
            }
            (Kind::Bulk(job), _) => {
                let button = match work.standing {
                    Standing::Failed => again_button(session, job),
                    standing => pause_button(session, job, standing == Standing::Going),
                };
                Some(button.into_any_element())
            }
            _ => None,
        }
    }

    fn tooltip(
        &self,
        session: &Entity<Session>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + use<> + 'static {
        let (work, last) = (self.work.clone(), self.said.whole());
        Tooltip::following(session, move |session| {
            let now = doing(session).into_iter().find(|it| it.is_same(&work));
            let said = now.map(|work| words_of(session, &work).whole());
            said.unwrap_or_else(|| last.clone())
        })
    }

    pub fn draw(&self, index: usize, session: &Entity<Session>, cx: &App) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let (state, work) = (session.read(cx), &self.work);
        let mark = match &work.account {
            Some(id) => div().children(account_stamp(state, id, 22.)),
            None => div().child(icon(IconName::Postmark, dp(16.), palette.muted)),
        };
        let end = if self.is_over {
            let symbol = self
                .is_done(state)
                .then(|| icon(IconName::Check, dp(16.), palette.muted));
            div().children(symbol)
        } else {
            div().children(self.button(session, cx))
        };
        let has_bar = !self.is_over && work.is_going() && work.total > 0;
        // A bar belongs to its work, wherever the row stands.
        let bar = has_bar.then(|| {
            let id = gpui::SharedString::from(format!("{:?} {:?}", work.kind, work.account));
            ProgressBar::new(id, self.said.what.clone(), work.done, work.total)
        });
        let is_standstill = work.kind == Kind::Check && work.account.is_some() && !has_bar;
        let text = div()
            .flex_1()
            .min_w_0()
            .child(if is_standstill {
                // The word that decides stands at the end in many languages.
                // It has the room of the bar, which a mailbox at rest has not.
                div().line_clamp(2).child(self.said.what.clone())
            } else {
                div().truncate().child(self.said.what.clone())
            })
            .children(self.said.more.clone().map(|more| {
                div()
                    .truncate()
                    .type_note()
                    .text_color(palette.muted)
                    .child(more)
            }));
        div()
            .id(("doing", index))
            .debug_selector(|| format!("doing {index}"))
            .tooltip_show_delay(TOOLTIP_DELAY)
            .tooltip(self.tooltip(session))
            .h(dp(ROW))
            .flex()
            .flex_none()
            .flex_col()
            .justify_center()
            .gap(dp(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(mark.w(dp(MARK)).flex().flex_none())
                    .child(text)
                    .child(end.flex_none()),
            )
            .when(!is_standstill, |row| {
                row.child(div().h(dp(4.)).pl(dp(MARK + 8.)).children(bar))
            })
    }
}
