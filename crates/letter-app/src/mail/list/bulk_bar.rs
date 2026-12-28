//! The bar below the list: how much is ticked, and what can be done with it.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, SharedString, Window, div,
    ease_out_quint, prelude::*, px,
};
use letter_mail::{FolderRole, MailChange};
use rust_i18n::t;

use super::{ListPane, question::Question};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        plural::{grouped, plural},
        ui::{IconName, TypeScale, dp, icon, inner_ring},
    },
};

const HEIGHT: f32 = 52.;
const RISING: Duration = Duration::from_millis(120);

/// What a button of the bar does.
type Act = fn(&mut Session, &mut Context<Session>);

/// What the bar has room for. The other keys of a row work as well.
///
/// Icon, text, key and act of each button.
const ACTS: [(IconName, &str, &str, Act); 6] = [
    (IconName::Archive, "action.archive", "E", |session, cx| {
        session.act_on_selection(MailChange::Move(FolderRole::Archive), cx);
    }),
    (IconName::MailOpen, "list.many.seen", "M", |session, cx| {
        session.toggle_seen(cx);
    }),
    (
        IconName::FolderInput,
        "list.many.move",
        "V",
        |session, cx| {
            session.choose_folder(cx);
        },
    ),
    (IconName::Clock, "act.later", "L", |session, cx| {
        session.put_ticked_away(cx);
    }),
    (IconName::Spam, "act.spam", "B", |session, cx| {
        session.judge_ticked(cx);
    }),
    (IconName::Trash, "action.delete", "Del", |session, cx| {
        session.delete_current(cx);
    }),
];

impl ListPane {
    /// The bar comes up from below when the pointer ticked a row; after a key
    /// it just stands there. `None` while there is nothing to say.
    pub(super) fn bulk_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let is_asking = self.session.read(cx).question().is_some();
        if is_asking && !self.is_asking {
            // Enter says yes, wherever the keyboard was. When the button goes,
            // the page has the focus again.
            window.focus(&self.yes, cx);
        }
        self.is_asking = is_asking;
        let bar = self.bar(cx);
        if bar.is_none() || window.last_input_was_keyboard() {
            self.is_bar_moving = false;
        } else if !self.has_bar {
            self.is_bar_moving = true;
        }
        self.has_bar = bar.is_some();
        let bar = bar?;
        if !self.is_bar_moving {
            return Some(bar.into_any_element());
        }
        let rise = Animation::new(RISING).with_easing(ease_out_quint());
        let bar = bar.relative().with_animation("rise", rise, |bar, phase| {
            bar.top(px(12. * (1. - phase))).opacity(phase)
        });
        Some(bar.into_any_element())
    }

    fn bar(&self, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        if let Some(question) = session.question() {
            return Some(self.asking(question, cx));
        }
        let (count, beyond) = session.ticked_count()?;
        let palette = Palette::of(cx);
        let has_words = session.is_wide();
        // Without room the keys and the count of hidden rows go first.
        let is_roomy = has_words && !session.is_cramped;
        let beyond = (beyond > 0 && is_roomy).then(|| {
            div()
                .pr(dp(10.))
                .text_color(palette.bulk_muted)
                .child(plural("list.many.beyond", beyond as u64))
        });
        let alike = session.alike().filter(|_| has_words).map(|alike| {
            let count = grouped(alike.ids.len() as u64);
            let words = t!("list.many.alike", name = alike.name, count = count);
            self.button(
                "alike",
                None,
                words.into_owned(),
                None,
                Session::select_alike,
                cx,
            )
            .bg(palette.on_bulk.opacity(0.14))
            .max_w(dp(280.))
            .mr(dp(6.))
        });
        // Beside an open mail the count needs the room; the keys still work.
        let is_shown = |name: &str| has_words || !matches!(name, "act.later" | "act.spam");
        let acts = ACTS.into_iter().filter(|(_, name, ..)| is_shown(name));
        let acts = acts.map(|(symbol, name, key, act)| {
            let name = match name {
                "list.many.seen" if session.is_selection_seen() => "list.many.unseen",
                "act.spam" if session.is_ticked_spam() => "act.not_spam",
                name => name,
            };
            let words = t!(name).into_owned();
            let label = if has_words { words } else { String::new() };
            let key = is_roomy.then_some(key);
            self.button(name, Some(symbol), label, key, act, cx)
                .aria_label(t!(name).into_owned())
        });
        let count = grouped(count as u64);
        Some(
            bar(palette)
                .child(
                    div()
                        .pl(dp(12.))
                        .pr(dp(10.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(t!("list.many.selected", count = count).into_owned()),
                )
                .children(beyond)
                .children(alike)
                .children(acts)
                .child(div().flex_1())
                .child(self.close_button(cx)),
        )
    }

    fn asking(&self, question: &Question, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let yes: Act = |session, cx| {
            session.answer_question(cx);
        };
        let note = question
            .whose()
            .map(|whose| div().text_color(palette.bulk_muted).child(whose));
        let text = div()
            .min_w_0()
            .flex_1()
            .px(dp(12.))
            .flex()
            .flex_wrap()
            .gap_x(dp(10.))
            .whitespace_normal()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(question.asks()),
            )
            .children(note);
        let answers = div()
            .flex()
            .flex_none()
            .items_center()
            .child(
                self.button("yes", None, question.verb(), Some("Enter"), yes, cx)
                    .track_focus(&self.yes)
                    .bg(palette.on_bulk.opacity(0.14))
                    .mr(dp(6.)),
            )
            .child(self.close_button(cx));
        let bar = bar(palette);
        if self.session.read(cx).is_wide() {
            bar.child(text).child(answers)
        } else {
            // The words need the whole width beside an open mail.
            bar.h_auto()
                .py(dp(8.))
                .flex_col()
                .items_stretch()
                .gap(dp(6.))
                .child(text.flex_none())
                .child(answers.justify_end())
        }
    }

    fn close_button(&self, cx: &Context<Self>) -> AnyElement {
        let close: Act = |session, cx| {
            session.clear_selection(cx);
        };
        let symbol = Some(IconName::Close);
        self.button("close-bulk", symbol, String::new(), Some("Esc"), close, cx)
            .aria_label(t!("action.cancel").into_owned())
            .into_any_element()
    }

    fn button(
        &self,
        id: &'static str,
        symbol: Option<IconName>,
        label: String,
        key: Option<&'static str>,
        act: Act,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let palette = Palette::of(cx);
        let session = self.session.clone();
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(SharedString::from(label.clone()))
            .h(dp(36.))
            .px(dp(9.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .hover(|style| style.bg(palette.on_bulk.opacity(0.11)))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                session.update(cx, act);
            })
            .children(symbol.map(|symbol| icon(symbol, dp(16.), palette.on_bulk)))
            .when(!label.is_empty(), |this| {
                this.child(div().min_w_0().truncate().child(label))
            })
            .children(key.map(|key| div().type_note().text_color(palette.bulk_muted).child(key)))
    }
}

fn bar(palette: Palette) -> Div {
    div()
        .h(dp(HEIGHT))
        .px(dp(12.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(2.))
        .overflow_hidden()
        .whitespace_nowrap()
        .bg(palette.bulk)
        .text_color(palette.on_bulk)
}
