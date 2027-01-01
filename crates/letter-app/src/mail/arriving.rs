//! The open mail until its thread was read from the store. What its row in the
//! list says stands at once where it will stand later, so nothing jumps.

use std::{cell::Cell, rc::Rc};

use gpui::{App, Context, Div, Focusable, KeyContext, Pixels, Window, canvas, div, prelude::*};
use letter_mail::{AnswerTo, MessageId};
use rust_i18n::t;

#[cfg(test)]
use super::writing::Editor as _;
use super::{
    Reader,
    message_head::{AVATAR, head, names, sender_picture},
    message_view::TEXT,
    reader::COLUMN,
    reading_page::{above_answer, column, sheet, side_by_side},
    toolbar::Opened,
};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    patience::{Patience, Sign},
    ui::{TypeScale, Working, dp, placeholder_bar, placeholder_text, watch_width},
};

/// The user wants to answer a mail that is not here yet, and may have begun.
pub(super) struct WantedAnswer {
    to: AnswerTo,
    written: String,
}

/// How high the empty field for an answer was when it was last on the screen.
#[derive(Clone, Default)]
pub(super) struct AnswerRoom(Rc<Cell<Option<Pixels>>>);

impl Reader {
    /// True while the thread is read: there is nothing to follow yet.
    pub(super) fn follow_arrival(&mut self, cx: &mut Context<Self>) -> bool {
        let mail = &self.session.read(cx).mail;
        let arriving = mail.arriving.as_ref().map(|it| it.id);
        if !mail.is_reading || arriving.is_some() && arriving != self.arriving {
            self.wanted = None;
        }
        if self.arriving.is_none() && arriving.is_some() {
            // The wait before may have been broken off, and nobody saw its end.
            self.patience = Patience::default().replaced();
        }
        self.arriving = arriving;
        if arriving.is_some() {
            (self.link_card, self.menu) = (None, None);
            cx.notify();
        }
        arriving.is_some()
    }

    /// Lets the user write an answer to the open mail, as soon as it is here.
    pub fn focus_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reply_to(AnswerTo::One, window, cx);
    }

    /// The same, to everybody who got the mail.
    pub fn focus_reply_to_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reply_to(AnswerTo::All, window, cx);
    }

    fn reply_to(&mut self, to: AnswerTo, window: &mut Window, cx: &mut Context<Self>) {
        // The command that opened the mail may be the one that answers it.
        self.follow_arrival(cx);
        if self.arriving.is_some() {
            let written = String::new();
            self.wanted = Some(WantedAnswer { to, written });
            return;
        }
        let is_opened = self.answer.update(cx, |answer, cx| {
            if to == AnswerTo::All {
                answer.address_to(to, cx);
            }
            answer.open_stopped(cx)
        });
        if !is_opened {
            window.focus(&self.answer.focus_handle(cx), cx);
        }
    }

    /// The field that was asked for is not there yet, and the keys mean it.
    pub fn is_awaiting_answer(&self, cx: &App) -> bool {
        let session = self.session.read(cx);
        self.wanted.is_some() && session.page.is_ground() && !session.is_messenger()
    }

    /// Keeps what a key writes until the field is there.
    pub fn write_ahead(&mut self, key: &str, text: Option<&str>) {
        let Some(wanted) = &mut self.wanted else {
            return;
        };
        match (key, text) {
            ("backspace", _) => drop(wanted.written.pop()),
            ("enter", _) => wanted.written.push('\n'),
            ("space", _) => wanted.written.push(' '),
            ("tab", _) | (_, None) => {}
            (_, Some(text)) => wanted.written.push_str(text),
        }
    }

    /// They were words for the search, and not for an answer.
    pub fn forget_answer(&mut self) {
        self.wanted = None;
    }

    /// The field is drawn in this frame and can have the keyboard after it.
    fn fulfil_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.wanted.is_none() {
            return;
        }
        cx.defer_in(window, |this, window, cx| {
            // Before that a draft or a stopped answer would stay unseen behind
            // the new words.
            if this.arriving.is_some() || !this.answer.update(cx, |answer, _| answer.has_looked()) {
                return;
            }
            let Some(wanted) = this.wanted.take() else {
                return;
            };
            let stack = window.context_stack();
            let is_busy = |it: &KeyContext| it.contains("TextField") || it.contains("Sheet");
            if stack.iter().any(is_busy) {
                // The user went on to write somewhere else.
                this.answer
                    .update(cx, |answer, cx| answer.append(&wanted.written, cx));
            } else if wanted.written.is_empty() {
                this.reply_to(wanted.to, window, cx);
            } else {
                this.answer.update(cx, |answer, cx| {
                    if wanted.to == AnswerTo::All {
                        answer.address_to(wanted.to, cx);
                    }
                    answer.append(&wanted.written, cx);
                });
                window.focus(&this.answer.focus_handle(cx), cx);
            }
        });
    }

    /// Whether the field for an answer has the keyboard, and its text.
    #[cfg(test)]
    pub fn answer_field(&self, window: &Window, cx: &App) -> (bool, String) {
        let answer = self.answer.read(cx);
        let is_focused = answer.focus_handle(cx).is_focused(window);
        (is_focused, answer.text_field().read(cx).text().to_owned())
    }

    pub(super) fn reply_box(&self, cx: &Context<Self>) -> Div {
        let room = self.answer_room.clone();
        let is_empty = self.answer.read(cx).is_empty(cx);
        let measure = move |bounds: gpui::Bounds<Pixels>, _: &mut Window, _: &mut App| {
            if is_empty {
                room.0.set(Some(bounds.size.height));
            }
        };
        let measured = canvas(measure, |_, (), _, _| {}).absolute().inset_0();
        below_text(cx).relative().child(
            div()
                .w_full()
                .max_w(dp(COLUMN))
                .px(dp(24.))
                .py(dp(12.))
                .child(self.answer.clone())
                .child(measured.size_full()),
        )
    }

    /// The page while the mail is on its way, and the sign of a wait that goes
    /// on until its text is there.
    pub(super) fn arriving_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let mail = &self.session.read(cx).mail;
        let arriving = mail.arriving.as_ref().map(|it| it.id);
        let is_textless = !mail.thread.is_empty() && self.dossier.is_none();
        let waits = arriving.is_some() || is_textless;
        self.sign = self.patience.sign(waits, cx);
        let Some(id) = arriving else {
            self.fulfil_answer(window, cx);
            return None;
        };
        let opened = self.opened(id, cx);
        let attention = &self.session.read(cx).attention;
        let has_card = opened.key.as_ref().is_some_and(|key| {
            attention.case_of(key).is_some() || attention.unclear_row(key).is_some()
        });
        let is_beside = has_card && self.is_roomy(window, cx);
        let card = is_beside.then(|| self.card_width(window));
        let text = div().child(sheet(self.known_of(id, cx), is_beside));
        let height = self.answer_room.0.get();
        let answer = below_text(cx).children(height.map(|height| div().h(height)));
        let letter = above_answer(text, answer);
        let beside = card.map(|width| div().w(width).h_full().flex_none());
        let page = div()
            .debug_selector(|| "arriving".into())
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(watch_width(&cx.entity(), |this| &mut this.width))
            .child(self.toolbar(&opened, window, cx));
        Some(page.child(side_by_side(card, window, |sheet| {
            sheet.child(letter).children(beside)
        })))
    }

    fn opened(&self, id: MessageId, cx: &App) -> Opened {
        let row = self.session.read(cx).mail.rows.message(id);
        Opened {
            id,
            key: row.map(|row| row.key.clone()),
            account: row.map(|row| row.account.clone()),
            is_flagged: row.is_some_and(|row| row.state.flagged),
            is_late: true,
        }
    }

    /// Subject and sender, which the list knows, and room where it does not.
    fn known_of(&self, id: MessageId, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let row = self.session.read(cx).mail.rows.message(id);
        let subject = row.map_or_else(String::new, |row| row.subject.clone());
        let subject = match subject.is_empty() && row.is_some() {
            true => t!("mail.no_subject").into_owned(),
            false => subject,
        };
        let title = div()
            .debug_selector(|| "subject".into())
            .min_h(dp(36.))
            .pb(dp(8.))
            .type_title()
            .child(subject);
        let sender = match row {
            Some(row) => {
                let picture = sender_picture(&row.from, self.kind_of(id, cx), cx);
                let date = DateLabel::new(row.sent_at).full();
                head(picture, names(&row.from, String::new(), cx)).child(
                    div()
                        .flex_none()
                        // Two buttons stand behind it later.
                        .pr(dp(72.))
                        .type_note()
                        .text_color(palette.muted)
                        .child(date),
                )
            }
            None => {
                let picture = div().size(dp(AVATAR)).flex_none().rounded_full();
                let name = div().child(placeholder_bar(dp(160.), cx));
                head(picture.bg(palette.border), name)
            }
        };
        let waiting = (self.sign == Sign::Shown).then(|| waiting_text(cx));
        let message = div().py(dp(16.)).child(sender).children(waiting);
        column().child(title).child(message)
    }
}

/// Stands where the text will stand.
pub(super) fn waiting_text(cx: &App) -> Div {
    let words = t!("letter.loading").into_owned();
    div()
        .pt(dp(16.))
        .max_w(dp(TEXT))
        .child(Working::new("letter-loading", words))
        .child(placeholder_text(cx).pt(dp(8.)))
}

fn below_text(cx: &App) -> Div {
    div()
        .flex_none()
        .flex()
        .justify_center()
        .border_t_1()
        .border_color(Palette::of(cx).border)
}
