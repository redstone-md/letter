use gpui::{Context, Div, Entity, Window, div, prelude::*};
use rust_i18n::t;

use super::{
    step::{Act, Step},
    words::fault_words,
};
use crate::{
    session::Session,
    settings::row::row,
    shared::{
        dates::DateLabel,
        phrase::colon,
        size::size,
        ui::{Button, FaultLine, Toggle, Working, dp, section_title},
    },
};

/// "Updates" on the settings page.
pub struct UpdateSection {
    session: Entity<Session>,
}

impl UpdateSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

    fn daily(&self, host: &str, cx: &Context<Self>) -> Div {
        let is_on = self.session.read(cx).settings.updates.daily;
        let title = t!("updates.daily").into_owned();
        let hint = t!("updates.daily_hint", host = host).into_owned();
        let session = self.session.clone();
        let toggle = Toggle::new("daily-updates", title.clone(), is_on, move |on, _, cx| {
            session.update(cx, |session, cx| session.set_daily_updates(on, cx));
        });
        row(title, Some(hint.into()), toggle, cx)
    }

    /// The version that runs, and when GitHub was asked last.
    fn check(&self, host: &str, cx: &Context<Self>) -> Div {
        let state = &self.session.read(cx).updates;
        let hint = match state.answered {
            _ if state.is_asking => t!("updates.checking", host = host).into_owned(),
            None => t!("updates.never_asked").into_owned(),
            Some(at) => {
                let looked = colon(t!("updates.looked"), DateLabel::new(at).full());
                // A fault or an offer below says more.
                if state.offer.is_some() || state.question_fault.is_some() {
                    looked
                } else {
                    format!("{} {looked}", t!("updates.current"))
                }
            }
        };
        let session = self.session.clone();
        let check = Button::new("check-updates", t!("updates.act.check"))
            .disabled(!state.may_ask())
            .on_click(move |_, _, cx| session.update(cx, Session::check_for_update));
        let title = t!("updates.now", version = env!("CARGO_PKG_VERSION"));
        // Its room is always there, so that the button never moves.
        let sign = Working::new("updates-checking", t!("updates.checking", host = host));
        let sign = sign.silent_words().of_a_server();
        let sign = sign.in_place_of(state.is_asking, div().size(dp(16.)));
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .child(sign)
            .child(check);
        row(title.into_owned(), Some(hint.into()), controls, cx)
    }

    fn offer(&self, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let state = &session.updates;
        let offer = state.offer.as_ref()?;
        let step = Step::of(state, session.installation()?)?;
        // Nobody has to be freed from a line on this page.
        let acts = step.acts.iter().filter(|act| **act != Act::Later);
        let buttons = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .children(step.bar())
            .children(step.is_working.then(|| {
                let sign = Working::new("update-works", step.text.clone());
                sign.silent_words().patient()
            }))
            .children(acts.map(|act| act.button(&self.session, cx)));
        if step.is_fault {
            let line = FaultLine::new(step.text).action(buttons);
            return Some(div().pt(dp(8.)).child(line));
        }
        let about = t!(
            "updates.about",
            date = DateLabel::whole_day(DateLabel::new(offer.published()).date()),
            size = size(offer.size())
        );
        Some(row(step.text, Some(about.into_owned().into()), buttons, cx))
    }
}

impl Render for UpdateSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let Some(host) = session.update_host() else {
            return div();
        };
        let fault = session.updates.question_fault.as_ref().map(fault_words);
        div()
            .child(section_title(t!("updates.title").into_owned(), cx))
            .child(self.daily(host, cx))
            .child(self.check(host, cx))
            .children(fault.map(|words| div().pt(dp(8.)).child(FaultLine::new(words))))
            .children(self.offer(cx))
    }
}
