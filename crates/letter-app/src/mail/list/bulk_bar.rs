//! The bar below the list: how much is ticked, and what can be done with it.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, SharedString, Window, div,
    ease_out_quint, prelude::*, px,
};
use letter_mail::{FolderRole, MailChange};
use rust_i18n::t;

use super::ListPane;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        plural::{grouped, plural},
        ui::{
            IconName, Ruler, TOOLTIP_DELAY, Tooltip, TypeScale, dp, icon, inner_ring, watch_width,
            wordy,
        },
    },
};

const HEIGHT: f32 = 52.;
/// Size of the words, and of the keys and notes.
const TEXT: f32 = 14.;
const NOTE: f32 = 12.;
/// A button that shows its sign, and the gap behind it.
const SIGN: f32 = 36.;
/// The gap between the sign, the words and the key of a button.
const GAP: f32 = 8.;
/// The edges of the bar, the air around the count, and the button that closes
/// it.
const AROUND: f32 = 104.;
/// The longest offer to take everything that is alike, and the air around it.
const LONGEST_OFFER: f32 = 280.;
const OFFER: f32 = 26.;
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
        let bar = self.bar(window, cx);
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
        let bar = bar.with_animation("rise", rise, |bar, phase| {
            bar.top(px(12. * (1. - phase))).opacity(phase)
        });
        Some(bar.into_any_element())
    }

    fn bar(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let (count, beyond) = session.ticked_count()?;
        let palette = Palette::of(cx);
        let count = t!("list.many.selected", count = grouped(count as u64)).into_owned();
        let beyond = (beyond > 0).then(|| plural("list.many.beyond", beyond as u64));
        // Beside an open mail the count needs the room; the keys still work.
        let is_wide = session.is_wide();
        let alike = session.alike().filter(|_| is_wide).map(|alike| {
            let count = grouped(alike.ids.len() as u64);
            t!("list.many.alike", name = alike.name, count = count).into_owned()
        });
        let is_shown = |name: &str| is_wide || !matches!(name, "act.later" | "act.spam");
        let acts = ACTS.into_iter().filter(|(_, name, ..)| is_shown(name));
        let acts = acts.map(|(symbol, name, key, act)| {
            let name = match name {
                "list.many.seen" if session.is_selection_seen() => "list.many.unseen",
                "act.spam" if session.is_ticked_spam() => "act.not_spam",
                name => name,
            };
            (symbol, name, t!(name).into_owned(), key, act)
        });
        let acts: Vec<_> = acts.collect();

        // Without room the keys and the count of hidden rows go first, then
        // the words, from the last button on. Every sign stays.
        let ruler = Ruler::new(window);
        let offer = alike.as_deref().map_or(px(0.), |words| {
            let words = ruler.words(words, TEXT).min(ruler.dp(LONGEST_OFFER));
            words + ruler.dp(OFFER)
        });
        let signs = ruler.dp(AROUND + SIGN * acts.len() as f32);
        let room = self.width.unwrap_or_default() - signs - ruler.words(&count, TEXT) - offer;
        let words = acts
            .iter()
            .map(|(_, _, words, ..)| ruler.words(words, TEXT) + ruler.dp(GAP));
        let words: Vec<_> = words.collect();
        let extras = acts
            .iter()
            .map(|(.., key, _)| ruler.words(key, NOTE) + ruler.dp(GAP));
        let extras = extras.chain(
            beyond
                .iter()
                .map(|it| ruler.words(it, NOTE) + ruler.dp(10.)),
        );
        let whole = words
            .iter()
            .copied()
            .chain(extras)
            .fold(px(0.), |sum, it| sum + it);
        let is_roomy = is_wide && whole <= room;
        let wordy = if is_wide { wordy(room, words) } else { 0 };

        let acts = acts.into_iter().enumerate();
        let acts = acts.map(|(index, (symbol, name, words, key, act))| {
            let label = if index < wordy {
                words.clone()
            } else {
                String::new()
            };
            let shown = is_roomy.then_some(key);
            self.button(name, Some(symbol), label, shown, act, cx)
                .aria_label(words.clone())
                .when(index >= wordy, |this| {
                    this.tooltip_show_delay(TOOLTIP_DELAY)
                        .tooltip(Tooltip::of(words, Some(key.into())))
                })
        });
        let alike = alike.map(|words| {
            self.button("alike", None, words, None, Session::select_alike, cx)
                .bg(palette.on_bulk.opacity(0.14))
                .max_w(dp(LONGEST_OFFER))
                .flex_shrink(1.)
                .min_w_0()
                .mr(dp(6.))
        });
        let beyond = beyond.filter(|_| is_roomy).map(|words| {
            div()
                .pr(dp(10.))
                .text_color(palette.bulk_muted)
                .child(words)
        });
        Some(
            bar(palette)
                .child(watch_width(&cx.entity(), |this| &mut this.width))
                .child(
                    div()
                        .pl(dp(12.))
                        .pr(dp(10.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(count),
                )
                .children(beyond)
                .children(alike)
                .children(acts)
                .child(div().flex_1())
                .child(self.close_button(cx)),
        )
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
            .debug_selector(|| id.to_owned())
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
        .relative()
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
