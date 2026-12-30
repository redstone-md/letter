use gpui::{Context, Div, Entity, SharedString, Window, div, prelude::*};
use letter_language::Language;
use letter_updates::{CompleteFile, Offer};
use rust_i18n::t;

use super::words::fault_words;
use crate::{
    session::{Session, updates::UpdateState},
    settings::row::row,
    shared::{
        dates::DateLabel,
        palette::Palette,
        size::size,
        ui::{Button, FaultLine, Toggle, TypeScale, dp, section_title},
    },
};

pub struct UpdateSection {
    session: Entity<Session>,
}

impl UpdateSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

    fn button(
        id: &'static str,
        label: impl Into<SharedString>,
        act: fn(&mut Session, &mut Context<Session>),
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| {
            this.session.update(cx, act);
        }))
    }

    fn daily(&self, host: &str, address: String, cx: &Context<Self>) -> Div {
        let is_on = self.session.read(cx).settings.updates.daily == Some(true);
        let title = t!("updates.daily").into_owned();
        let hint = format!(
            "{}\n{}",
            t!("updates.daily_hint", host = host),
            t!("updates.from", address = address)
        );
        let session = self.session.clone();
        let toggle = Toggle::new("daily-updates", title.clone(), is_on, move |on, _, cx| {
            session.update(cx, |session, cx| session.set_daily_updates(on, cx));
        });
        row(title, Some(hint.into()), toggle, cx)
    }

    fn check(&self, host: &str, state: &UpdateState, cx: &Context<Self>) -> Div {
        let said = if state.is_asking {
            t!("updates.checking", host = host)
        } else if let Some(at) = state.answered.filter(|_| state.offer.is_none()) {
            t!("updates.current", time = DateLabel::new(at).time())
        } else if state.offer.is_none() && state.fault.is_none() {
            t!("updates.never_asked")
        } else {
            "".into()
        };
        let hint = (!said.is_empty()).then(|| said.into_owned().into());
        let check = Self::button(
            "check-updates",
            t!("updates.check"),
            Session::check_for_update,
            cx,
        )
        .disabled(state.is_asking);
        let version = env!("CARGO_PKG_VERSION");
        let title = t!("updates.now", version = version).into_owned();
        row(title, hint, check, cx)
    }

    fn offer(&self, offer: &Offer, state: &UpdateState, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let total = size(offer.size());
        let title = t!(
            "updates.offer",
            version = offer.version(),
            date = DateLabel::whole_day(DateLabel::new(offer.published()).date()),
            size = total
        );
        let (hint, control) = match (&state.ready, &state.download) {
            (Some(file), _) => (t!("updates.ready").into_owned(), show(file)),
            (None, Some(download)) => (
                t!(
                    "updates.loading",
                    received = size(download.received),
                    size = total
                )
                .into_owned(),
                Self::button(
                    "stop-download",
                    t!("updates.stop"),
                    Session::stop_download,
                    cx,
                ),
            ),
            (None, None) => (
                t!("updates.download_hint").into_owned(),
                Self::button(
                    "download-update",
                    t!("updates.download"),
                    Session::download_update,
                    cx,
                )
                .primary(),
            ),
        };
        let notes = offer.notes(Language::current().tag());
        let notes = notes.filter(|notes| !notes.trim().is_empty());
        div()
            .child(row(title.into_owned(), Some(hint.into()), control, cx))
            .children(notes.map(|notes| {
                div()
                    .py(dp(8.))
                    .text_color(palette.muted)
                    .type_note()
                    .child(notes.trim().to_owned())
            }))
    }
}

/// Nothing installs it yet, so nothing is promised.
fn show(file: &CompleteFile) -> Button {
    let path = file.path.clone();
    Button::new("show-update", t!("updates.show_file"))
        .on_click(move |_, _, cx| cx.reveal_path(&path))
}

impl Render for UpdateSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let Some(updater) = &session.services.updates else {
            return div();
        };
        let (host, address) = (updater.address.host(), updater.address.to_string());
        let state = &session.updates;
        let fault = state.fault.as_ref().map(fault_words);
        let offer = state.offer.as_ref();
        div()
            .child(section_title(t!("updates.title").into_owned(), cx))
            .child(self.daily(host, address, cx))
            .child(self.check(host, state, cx))
            .children(fault.map(|words| div().pt(dp(8.)).child(FaultLine::new(words))))
            .children(offer.map(|offer| self.offer(offer, state, cx)))
    }
}
