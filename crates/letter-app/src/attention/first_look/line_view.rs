//! How a line of the first look is drawn.

use chrono::Utc;
use gpui::{AnyElement, Context, div, prelude::*};
use letter_attention::ReturnItem;
use rust_i18n::t;

use super::{
    FirstLookPage,
    lines::{Line, height},
};
use crate::{
    attention::{
        case_row::{CaseLine, RowForm},
        links::TextLink,
        summary_lines::{later_line, section_line},
        unclear_row::UnclearLine,
    },
    session::{FoundLine, Page, Session},
    shared::{
        palette::Palette,
        plural::{grouped, plural},
        ui::{Button, TypeScale, dp},
    },
};

impl FirstLookPage {
    pub(super) fn line(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some(line) = self.lines.get(index) else {
            return div().into_any_element();
        };
        let session = self.session.read(cx);
        let board = &session.attention.board;
        let muted = Palette::of(cx).muted;
        let plain = || {
            div()
                .w_full()
                .h(dp(height(line)))
                .px(dp(24.))
                .flex()
                .items_center()
        };
        match line {
            Line::Note(text) => plain()
                .text_color(muted)
                .child(div().truncate().child(text.clone()))
                .into_any_element(),
            Line::SignIn(count) => {
                let go = Button::new("sign-in-waiting", t!("first_look.sign_in"))
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.update(cx, Session::sign_in_waiting);
                    }));
                plain()
                    .gap(dp(12.))
                    .child(
                        div()
                            .truncate()
                            .child(plural("first_look.need_sign_in", *count)),
                    )
                    .child(go)
                    .into_any_element()
            }
            Line::Found(FoundLine::Case(id)) => {
                let case = board.needs_me.iter().find(|case| case.id == *id).cloned();
                let row = case.map(|case| CaseLine {
                    session: self.session.clone(),
                    case,
                    form: RowForm::Found,
                    now: Utc::now(),
                });
                let over = Palette::of(cx).hover;
                div()
                    .when(self.figure.is_pointed(*id), |this| this.bg(over))
                    .children(row)
                    .into_any_element()
            }
            Line::Found(FoundLine::Withheld(count)) => plain()
                .child(self.link(
                    "withheld",
                    plural("now.new", *count as u64),
                    Session::release_rows,
                ))
                .into_any_element(),
            Line::Found(FoundLine::More(count)) => plain()
                .child(self.link(
                    "open-all",
                    plural("first_look.open_all", *count as u64),
                    Session::show_all_found,
                ))
                .into_any_element(),
            Line::Found(FoundLine::Party(who, count)) => plain()
                .gap(dp(8.))
                .text_color(muted)
                .child(div().truncate().child(who.clone()))
                .child(grouped(*count as u64))
                .into_any_element(),
            Line::UnclearHead => {
                let title = t!("place.unclear").into_owned();
                let sort_out = self.link(
                    "sort-out",
                    t!("act.sort_out").into_owned(),
                    |session, cx| session.show(Page::Unclear, cx),
                );
                section_line(title, Some(board.unclear.total), cx)
                    .child(div().flex_1())
                    .child(sort_out.keys("G U"))
                    .into_any_element()
            }
            Line::Unclear(key) => {
                let item = ReturnItem::Mail(key.clone());
                let row = session.attention.unclear_entry(&item).cloned();
                let row = row.map(|entry| UnclearLine {
                    session: self.session.clone(),
                    entry,
                });
                div().children(row).into_any_element()
            }
            Line::Later => later_line(&self.session, cx).into_any_element(),
            Line::Reading(reading) => self.reading(*reading, cx).into_any_element(),
            Line::Hints => plain()
                .type_note()
                .text_color(muted)
                .child(t!("first_look.hints").into_owned())
                .into_any_element(),
        }
    }

    fn link(
        &self,
        id: &'static str,
        words: String,
        act: fn(&mut Session, &mut Context<Session>),
    ) -> TextLink {
        let session = self.session.clone();
        TextLink::new(id, words, move |_, _, cx| session.update(cx, act))
    }
}
