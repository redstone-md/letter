//! The open thread with its card: beside the text where there is room, above
//! it elsewhere.

use gpui::{AnyElement, Context, Div, Pixels, SharedString, Window, div, prelude::*};
use letter_attention::{CaseId, CaseState};
use letter_core::TextPart;
use letter_mail::Message;
use rust_i18n::t;

use super::{
    Reader, accept_files,
    case_card::{Meeting, column_width, lines},
    module_panel,
    reader::COLUMN,
    signs::Signs,
    toolbar::Opened,
};
use crate::shared::{
    palette::Palette,
    ui::{IconName, TypeScale, dp, empty_state, watch_width},
};

/// From this width on the card stands beside the text.
const ROOMY: f32 = 820.;
/// A line longer than this is tiring to read.
const TEXT: f32 = 728.;
/// Room between the text and the card.
const GAP: f32 = 72.;

impl Reader {
    /// The newest invitation of the thread.
    fn meeting(&self, thread: &[Message], cx: &gpui::App) -> Option<Meeting> {
        let dossier = self.dossier.as_ref()?;
        let (message, part) = dossier.invitation(thread)?;
        let session = self.session.read(cx);
        let account = session.account(&message.account);
        Some(Meeting {
            message: message.id,
            part: part.clone(),
            news: dossier.meeting.clone(),
            given: session.given_answer(message.id),
            is_own: account.is_some_and(|account| {
                let organiser = part.organiser.as_ref();
                organiser.is_some_and(|it| account.identity_of(&it.email).is_some())
            }),
            file: Meeting::file_among(&message.attachments),
            is_open: session.can_finish(),
            is_beside_case: false,
            case: None,
            trust: self.trust(message.id),
        })
    }

    fn open_case(&self) -> Option<CaseId> {
        let file = self.dossier.as_ref()?.case.as_ref()?;
        (file.case.state != CaseState::Done).then_some(file.case.id)
    }

    /// Why a mail is not clear, and what settles it.
    fn doubts(&self, selected: &Message, cx: &Context<Self>) -> Option<Div> {
        let attention = &self.session.read(cx).attention;
        let row = attention.unclear_row(&selected.key).cloned()?;
        Some(self.doubts_card(&row, cx))
    }

    /// The card of the thread. An invitation takes the place of its case, unless
    /// the case asks for more: a date or a loss must never be hidden.
    fn side_card(&mut self, thread: &[Message], cx: &mut Context<Self>) -> Option<Div> {
        let meeting = self.meeting(thread, cx);
        let says_all = meeting.as_ref().is_some_and(|meeting| {
            let mut case = self.dossier.iter().filter_map(|known| known.case.as_ref());
            case.all(|file| meeting.says_all_of(file))
        });
        if says_all && let Some(meeting) = meeting {
            let meeting = Meeting {
                case: self.open_case(),
                ..meeting
            };
            return Some(self.meeting_card(&meeting, cx));
        }
        let Some(file) = self.dossier.as_ref().map(|dossier| dossier.case.as_ref()) else {
            // The room is kept, so that nothing jumps when it is read.
            let attention = &self.session.read(cx).attention;
            let mut keys = thread.iter().map(|message| &message.key);
            return keys.any(|key| attention.case_of(key).is_some()).then(div);
        };
        let file = file?.clone();
        self.lines = lines(&file);
        let shown = self.lines.clone();
        let card = self.case_card(&file, &shown, cx);
        // Only one of the two cards settles the thread.
        let meeting = meeting.map(|meeting| Meeting {
            is_beside_case: true,
            ..meeting
        });
        let meeting = meeting.map(|meeting| self.meeting_card(&meeting, cx).mt(dp(16.)));
        Some(div().flex().flex_col().child(card).children(meeting))
    }

    /// Before the first frame was measured, the usual columns are assumed.
    pub(super) fn is_roomy(&self, window: &Window, cx: &gpui::App) -> bool {
        let rem = window.rem_size();
        let assumed = || {
            let beside = if self.session.read(cx).is_wide() {
                240.
            } else {
                600.
            };
            window.viewport_size().width - dp(beside).to_pixels(rem)
        };
        self.width.unwrap_or_else(assumed) >= dp(ROOMY).to_pixels(rem)
    }

    fn title(&self, selected: &Message, cx: &Context<Self>) -> Div {
        let subject = if selected.subject.is_empty() {
            t!("mail.no_subject").into_owned()
        } else {
            selected.subject.clone()
        };
        let part = TextPart::Subject;
        let subject = self.subject_in_place(selected, cx).unwrap_or(subject);
        let marks = self.marks_unless_translated(selected.id, part, &subject, cx);
        let id = SharedString::from("subject");
        let signs = Signs::plain(&subject);
        self.marked_text(id, selected.id, subject, marks, signs, cx)
            .debug_selector(|| "subject".into())
            .pb(dp(8.))
            .type_title()
    }

    fn letter_column(
        &mut self,
        selected: &Message,
        thread: &[Message],
        (above, below): (Option<Div>, Option<Div>),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let last = thread.len().saturating_sub(1);
        let is_open = |index: usize| {
            let id = thread[index].id;
            index == last || id == selected.id || self.unfolded.contains(&id)
        };
        let places: Vec<_> = (0..thread.len()).collect();
        let runs = places.chunk_by(|one, next| !is_open(*one) && !is_open(*next));
        let runs: Vec<_> = runs
            .map(|run| (run[0], run.len(), is_open(run[0])))
            .collect();
        let messages: Vec<AnyElement> = runs
            .into_iter()
            .map(|(index, count, is_open)| {
                if is_open {
                    self.open_message(index, &thread[index], window, cx)
                        .into_any_element()
                } else {
                    Self::folded_messages(index..index + count, cx)
                }
            })
            .collect();
        column()
            .child(div().track_focus(&self.beginning.clone().tab_index(0).tab_stop(false)))
            .child(self.title(selected, cx))
            .children(above.map(|card| card.max_w(dp(TEXT)).pb(dp(20.))))
            .children(messages)
            .children(below.map(|card| card.max_w(dp(TEXT)).mt(dp(20.))))
    }

    /// A key that opens another mail must act on the next frame, so the page
    /// draws what it has and fills in the rest when it is read.
    fn page(&mut self, selected: &Message, window: &Window, cx: &mut Context<Self>) -> Div {
        let thread = self.session.read(cx).mail.thread.clone();
        self.lines.clear();
        let card = self.side_card(&thread, cx);
        let doubts = self.doubts(selected, cx);
        let is_any = card.is_some() || doubts.is_some();
        // The text keeps its place when its case is settled somewhere else.
        self.keeps_column |= is_any;
        let is_beside = self.keeps_column && self.is_roomy(window, cx);
        let column = is_beside.then(|| self.card_width(window));
        let (beside, above, below) = if is_beside {
            let column = div().flex().flex_col().gap(dp(16.));
            (Some(column.children(card).children(doubts)), None, None)
        } else {
            // What it is about and from whom comes first there, so the card is
            // one line until it is wanted whole.
            let short = self.short_card(cx).filter(|_| !self.card.is_unfolded);
            (None, short.or(card), doubts)
        };
        let text = self.letter_column(selected, &thread, (above, below), window, cx);
        let scrolled = sheet(text, is_beside)
            .id("letter")
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let text = div()
            .child(self.smooth.wrap(scrolled))
            .children(self.link_target(cx));
        let letter = above_answer(text, self.reply_box(cx));
        let beside = beside.zip(column).map(|(card, width)| {
            let (scroll, smooth) = &self.beside;
            let column = div()
                .id("card-column")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .pt(dp(16.))
                .pb(dp(24.))
                .pl(dp(8.))
                .pr(dp(24.))
                .child(card);
            let faded = smooth.wrap_faded(column, Palette::of(cx).surface);
            div().w(width).h_full().flex_none().child(faded)
        });
        let scroll = (self.scroll.clone(), self.smooth.clone());
        let line = self.wire.layer(self.card.active(), column, scroll);
        side_by_side(column, window, |sheet| {
            sheet.child(letter).children(beside).child(line)
        })
    }

    pub(super) fn card_width(&self, window: &Window) -> Pixels {
        let whole = self.width.unwrap_or_else(|| window.viewport_size().width);
        column_width(whole, window.rem_size())
    }
}

/// The column of the subject and the text.
pub(super) fn column() -> Div {
    div().w_full().px(dp(24.)).pt(dp(24.)).pb(dp(16.))
}

/// The sheet that the column lies on.
pub(super) fn sheet(column: Div, is_beside: bool) -> Div {
    div()
        .size_full()
        .flex()
        .items_start()
        .when(!is_beside, Styled::justify_center)
        .child(column.max_w(dp(if is_beside { TEXT } else { COLUMN })))
}

/// The text, and below it the room for an answer.
pub(super) fn above_answer(text: Div, answer: Div) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .child(text.relative().flex_1().min_h_0())
        .child(answer)
}

/// Lays the letter beside the card, which is `card` wide.
pub(super) fn side_by_side(
    card: Option<Pixels>,
    window: &Window,
    fill: impl FnOnce(Div) -> Div,
) -> Div {
    // On a wide screen the card stays near the words it speaks of.
    let whole = card.map(|card| card + dp(TEXT + GAP).to_pixels(window.rem_size()));
    let both = div().relative().size_full().when_some(whole, Styled::max_w);
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .justify_center()
        .child(fill(both.flex()))
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.wire.begin();
        if let Some(page) = self.arriving_page(window, cx) {
            return page;
        }
        let Some(selected) = self.session.read(cx).selected_message().cloned() else {
            return empty_state(IconName::Mail, t!("mail.choose").into_owned(), cx);
        };
        let page = self.page(&selected, window, cx);
        accept_files(div(), self.answer.read(cx).tray(), cx)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(watch_width(&cx.entity(), |this| &mut this.width))
            .child(self.toolbar(&Opened::from(&selected), window, cx))
            .children(module_panel(&self.session, cx))
            .child(page)
            .children(self.show_link_card(window, cx))
    }
}
