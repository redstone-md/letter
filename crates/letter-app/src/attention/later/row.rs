use gpui::{App, Div, Entity, SharedString, Stateful, Window, div, prelude::*};
use letter_attention::ReturnItem;
use rust_i18n::t;

use super::super::{
    action_bar::Decision, links::TextLink, reasons::quote, row_frame::row_frame, times::back_words,
};
use crate::{
    session::{
        Session,
        attention_state::{AskedRow, LaterRow},
    },
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Hover, dp},
    },
    workspace::{OpenPanel, Reply},
};

/// One thing that waits: until when, whom for, what, and what can be done.
#[derive(IntoElement)]
pub struct WaitingLine {
    session: Entity<Session>,
    item: ReturnItem,
    when: String,
    who: String,
    title: String,
    note: String,
    has_panel: bool,
    /// Whether a reminder can be written.
    can_write: bool,
}

impl WaitingLine {
    pub fn of(session: Entity<Session>, row: &LaterRow, cx: &App) -> Self {
        let has_panel = session.read(cx).panel_of(&row.item).is_some();
        let title = if row.who.is_empty() && row.title.is_empty() {
            t!("waiting.no_mail").into_owned()
        } else {
            row.title.clone()
        };
        let since = DateLabel::new(row.put_away_at).since();
        let note = if row.note.is_empty() {
            t!("waiting.since", date = since).into_owned()
        } else {
            quote(&row.note)
        };
        Self {
            session,
            item: row.item.clone(),
            when: back_words(row.until),
            who: row.who.clone(),
            title,
            note,
            has_panel,
            can_write: row.until_answer && row.message.is_some() && !has_panel,
        }
    }

    pub fn asked(session: Entity<Session>, row: &AskedRow) -> Self {
        let at = DateLabel::new(row.at).day();
        Self {
            session,
            item: ReturnItem::Mail(row.key.clone()),
            when: String::new(),
            who: row.to.clone(),
            title: row.subject.clone(),
            note: t!("waiting.asked_on", date = at).into_owned(),
            has_panel: false,
            can_write: true,
        }
    }

    fn answer(&self) -> Option<TextLink> {
        let item = self.item.clone();
        let session = self.session.clone();
        let act = move |id, label, act: fn(&mut Window, &mut App)| {
            TextLink::new(id, label, move |_: &gpui::ClickEvent, window, cx| {
                cx.stop_propagation();
                session.update(cx, |session, cx| session.focus_item(item.clone(), cx));
                act(window, cx);
            })
        };
        if self.has_panel {
            let label = t!("case.open_panel").into_owned();
            return Some(act("panel", label, |window, cx| {
                window.dispatch_action(Box::new(OpenPanel), cx);
            }));
        }
        self.can_write.then(|| {
            let label = t!("waiting.write").into_owned();
            act("write", label, |window, cx| {
                window.dispatch_action(Box::new(Reply), cx);
            })
            .keys("R")
        })
    }

    fn row(&self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let item = self.item.clone();
        let cursor = self.session.read(cx).attention.cursor.as_ref();
        let is_focused = cursor == Some(&item);
        let id = SharedString::from(format!("waiting {item:?}")).into();
        let hover = Hover::new(&id, window, cx);
        let is_active = is_focused || hover.is_over();
        let session = self.session.clone();
        let is_away = !self.when.is_empty();
        let back = (is_active && is_away).then(|| Decision::NeedsMe.icon_button(&session, &item));
        let done = is_active.then(|| Decision::Done.icon_button(&session, &item));
        let words = [&self.when, &self.who, &self.title, &self.note];
        let sentence = words.map(String::as_str).join(", ");
        hover
            .track(row_frame(id, 36., is_focused, window, cx))
            .aria_label(sentence)
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.open_item(item.clone(), cx));
            })
            .child(self.columns(cx))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(dp(12.))
                    .children(self.answer())
                    .children(back)
                    .children(done),
            )
    }

    fn columns(&self, cx: &App) -> Div {
        let muted = Palette::of(cx).muted;
        let text = |text: &str| div().truncate().child(text.to_owned());
        div()
            .flex_1()
            .min_w_0()
            .pl(dp(24.))
            .flex()
            .items_center()
            .overflow_hidden()
            .child(text(&self.when).w(dp(86.)).flex_none().text_color(muted))
            .child(
                text(&self.who)
                    .w(dp(170.))
                    .pr(dp(12.))
                    .flex_none()
                    .font_weight(gpui::FontWeight::SEMIBOLD),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap(dp(10.))
                    .overflow_hidden()
                    .child(text(&self.title).flex_none().max_w_full())
                    .child(text(&self.note).flex_1().min_w_0().text_color(muted)),
            )
    }
}

impl RenderOnce for WaitingLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.row(window, cx)
    }
}
