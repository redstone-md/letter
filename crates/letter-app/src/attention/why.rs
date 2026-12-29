//! Why something stands where it does, and how to change it (section 7.7).

use gpui::{
    App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Window, div, prelude::*,
};
use letter_attention::{Reason, ReturnItem, read_records};
use letter_core::Place;
use letter_mail::{MailStore, MessageId};
use rust_i18n::t;

use super::{
    reason_list::reason_list,
    sheet_frame::frame,
    statements::{self, Statement},
    why_reach::{OF_CASE, OF_MAIL},
};
use crate::{
    app::triage::{Fault, Prospect},
    session::Session,
    settings::how_letter_decides,
    shared::{
        palette::Palette,
        ui::{Button, TypeScale, dp},
    },
};

/// The words of the place where a mail stands.
fn place_words(place: Place) -> String {
    let key = match place {
        Place::NeedsMe => "place.needs_me",
        Place::Unclear => "place.unclear",
        Place::Later => "place.later",
        Place::Ordinary => "view.mail",
        Place::Quiet => "place.quiet",
        Place::Spam => "place.spam",
    };
    t!(key).into_owned()
}

pub struct WhySheet {
    session: Entity<Session>,
    /// Of the whole sheet.
    pub(super) focus: FocusHandle,
    title: String,
    place: String,
    is_case: bool,
    /// `None` until they are known.
    reasons: Option<Vec<Statement>>,
    prospect: Option<Prospect>,
    tells_rules: bool,
}

/// What only the store knows of a mail outside of Now and Unclear.
fn stored(store: &MailStore, id: MessageId) -> Result<(Place, Vec<Reason>), Fault> {
    let place = store.message(id)?.place;
    Ok((place, read_records(&store.facts(id)?).reasons))
}

/// Of a mail that is on no list of Now the open mail tells it.
pub fn title_of(session: &Session, item: &ReturnItem) -> String {
    let listed = session.attention.title_of(item);
    listed
        .or_else(|| session.selected_message().map(|mail| mail.subject.clone()))
        .unwrap_or_default()
}

impl WhySheet {
    pub fn new(session: Entity<Session>, item: ReturnItem, cx: &mut Context<Self>) -> Self {
        let state = session.read(cx);
        let case = state.open_case(&item);
        let board = &state.attention.board;
        let entry = state.attention.unclear_entry(&item);
        let mut unclear = entry.into_iter().flat_map(|entry| &entry.rows);
        let unclear = unclear.find(|row| ReturnItem::Mail(row.key.clone()) == item);
        let is_later = board.later.iter().any(|row| row.item == item);
        let (place, reasons) = match (case, unclear) {
            (Some(case), _) => (Place::NeedsMe, Some(statements::of_case(case))),
            (_, Some(row)) => (Place::Unclear, Some(statements::of_unclear(row))),
            _ if is_later => (Place::Later, None),
            _ => (Place::Ordinary, None),
        };
        let sheet = Self {
            focus: cx.focus_handle(),
            title: title_of(state, &item),
            place: place_words(place),
            is_case: case.is_some(),
            reasons,
            prospect: None,
            tells_rules: false,
            session: session.clone(),
        };
        let id = state.message_of(&item).or(state.current_message());
        sheet.look_up(item, id, is_later, cx);
        sheet
    }

    fn look_up(&self, item: ReturnItem, id: Option<MessageId>, is_later: bool, cx: &Context<Self>) {
        let services = &self.session.read(cx).services;
        let (desk, store) = (services.desk.clone(), services.store.clone());
        let is_known = self.reasons.is_some();
        let reading = cx.background_spawn(async move {
            let prospect = desk.decisions.prospect(&item);
            let wanted = id.filter(|_| !is_known);
            let reasons = wanted.map(|id| stored(&store, id)).transpose();
            let warn = |error: &Fault| tracing::warn!(%error, "a mail cannot be explained");
            (
                prospect.inspect_err(warn).unwrap_or_default(),
                reasons.inspect_err(warn).ok().flatten(),
            )
        });
        cx.spawn(async move |this, cx| {
            let (prospect, stored) = reading.await;
            this.update(cx, |sheet, cx| {
                sheet.prospect = Some(prospect);
                if let Some((place, reasons)) = stored {
                    if !is_later {
                        sheet.place = place_words(place);
                    }
                    sheet.reasons = Some(statements::said(&reasons));
                }
                sheet.reasons.get_or_insert_default();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn explanation(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let reasons = self.reasons.as_deref();
        let title = t!("why.stands_in", place = self.place).into_owned();
        let muted = |text: String| div().text_color(palette.muted).child(text);
        reason_list(title, reasons.unwrap_or_default(), cx)
            .px(dp(24.))
            .pb(dp(16.))
            .when(reasons.is_some_and(<[_]>::is_empty), |this| {
                this.child(muted(t!("why.no_reason").into_owned()))
            })
            .child(muted(t!("why.server").into_owned()))
    }

    fn changes(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let changes = if self.is_case {
            OF_CASE.as_slice()
        } else {
            OF_MAIL.as_slice()
        };
        let rows = changes.iter().map(|change| {
            let change = *change;
            let is_possible = self
                .prospect
                .as_ref()
                .is_none_or(|prospect| change.is_possible(prospect));
            let reach = match &self.prospect {
                Some(prospect) => change.reach(prospect),
                None => t!("why.loading").into_owned(),
            };
            let session = self.session.clone();
            let button = Button::new(change.label(), change.label())
                .disabled(!is_possible)
                .on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| change.carry_out(session, cx));
                });
            let button = match change.key() {
                Some(key) => button.key(key),
                None => button,
            };
            div()
                .flex()
                .items_center()
                .gap(dp(16.))
                .child(div().w(dp(220.)).flex_none().flex().child(button))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(palette.muted)
                        .child(reach),
                )
        });
        div()
            .px(dp(24.))
            .py(dp(16.))
            .flex()
            .flex_col()
            .gap(dp(8.))
            .bg(palette.raised)
            .border_t_1()
            .border_color(palette.border)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("why.change").into_owned()),
            )
            .children(rows)
    }

    fn head(&self, cx: &Context<Self>) -> Div {
        div()
            .px(dp(24.))
            .pt(dp(20.))
            .pb(dp(12.))
            .flex()
            .items_center()
            .gap(dp(24.))
            .child(
                div()
                    .flex_none()
                    .type_heading()
                    .child(t!("act.why").into_owned()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_color(Palette::of(cx).muted)
                    .child(self.title.clone()),
            )
    }

    fn foot(&self, cx: &Context<Self>) -> Div {
        let session = self.session.clone();
        div()
            .px(dp(24.))
            .py(dp(14.))
            .flex()
            .justify_between()
            .border_t_1()
            .border_color(Palette::of(cx).border)
            .child(div().debug_selector(|| "rules".into()).child(
                Button::new("rules", t!("deciding.title")).on_click(cx.listener(
                    |sheet, _, _, cx| {
                        sheet.tells_rules = !sheet.tells_rules;
                        cx.notify();
                    },
                )),
            ))
            .child(
                Button::new("close", t!("action.close"))
                    .key("Esc")
                    .on_click(move |_, _, cx| session.update(cx, Session::stop_asking)),
            )
    }
}

impl Focusable for WhySheet {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for WhySheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = div()
            .track_focus(&self.focus)
            .type_body()
            .child(self.head(cx))
            .child(self.explanation(cx))
            // Both at once would not fit into a low window.
            .child(if self.tells_rules {
                let rules = how_letter_decides(cx).px(dp(24.)).py(dp(16.));
                rules.border_t_1().border_color(Palette::of(cx).border)
            } else {
                self.changes(cx)
            })
            .child(self.foot(cx));
        let is_open = self.session.read(cx).attention.asking.is_some();
        let label = t!("act.why").into_owned();
        frame(&self.session, label, sheet, is_open, window, cx)
    }
}
