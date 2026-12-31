//! What the first look says while there is little to look at: how far the
//! reading is, what happens meanwhile, and what one could do.

use gpui::{Context, Div, FontWeight, div, prelude::*, px, relative};
use rust_i18n::t;

use super::FirstLookPage;
use crate::{
    session::{Page, Session},
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{Button, IconName, dp, icon},
    },
};

const FACTS: [(IconName, &str); 3] = [
    (IconName::Refresh, "welcome.reading.new_first"),
    (IconName::Inbox, "welcome.reading.appears"),
    (IconName::Lock, "welcome.reading.unchanged"),
];
const FACTS_HEIGHT: f32 = 128.;
const HEADING: f32 = 32.;
const CARD: f32 = 65.;
/// Between the finds and this.
const TOP: f32 = 20.;
/// Below the last line of either column.
const FOOT: f32 = 12.;

/// The line with everything that is only there while mail is being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// The three facts, until a find is more interesting.
    has_facts: bool,
    /// Two columns.
    is_wide: bool,
    /// Whoever took the tour finds it at the end.
    knows_tour: bool,
}

impl Reading {
    pub fn of(session: &Session, is_wide: bool, has_finds: bool) -> Option<Self> {
        session.is_reading_old_mail().then_some(Self {
            has_facts: is_wide || !has_finds,
            is_wide,
            knows_tour: session.settings.welcome.tour,
        })
    }

    pub fn is_wide(self) -> bool {
        self.is_wide
    }

    pub fn height(self) -> f32 {
        let cards = HEADING + 3. * CARD + FOOT;
        let columns = match (self.is_wide, self.has_facts) {
            (true, _) => cards.max(HEADING + FACTS_HEIGHT + FOOT),
            (false, true) => FACTS_HEIGHT + cards,
            (false, false) => cards,
        };
        TOP + columns
    }
}

type Act = fn(&mut Session, &mut Context<Session>);

impl FirstLookPage {
    pub(super) fn reading(&self, reading: Reading, cx: &Context<Self>) -> Div {
        let heading = |key: &str| {
            div()
                .h(dp(HEADING))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t!(key).into_owned())
        };
        let ink = Palette::of(cx).ink;
        let facts = reading.has_facts.then(|| {
            let facts = FACTS.map(|(symbol, words)| {
                div()
                    .mb(dp(10.))
                    .flex()
                    .gap(dp(12.))
                    .child(div().pt(dp(2.)).child(icon(symbol, dp(16.), ink)))
                    .child(div().flex_1().min_w_0().child(t!(words).into_owned()))
            });
            column()
                .when(reading.is_wide, |it| {
                    it.child(heading("welcome.reading.now"))
                })
                .when(!reading.is_wide, |it| it.h(dp(FACTS_HEIGHT)))
                .children(facts)
        });
        let mut cards: [(IconName, &str, Act); 3] = [
            (IconName::Sparkles, "tour", Session::start_example),
            (IconName::Info, "how", Session::show_rules),
            (IconName::Plus, "box", |session, cx| {
                session.show(Page::AddAccount, cx);
            }),
        ];
        if reading.knows_tour {
            cards.rotate_left(1);
        }
        let cards = cards.map(|(symbol, name, act)| self.card(symbol, name, act, cx));
        let meanwhile = column()
            .child(heading("welcome.reading.meanwhile"))
            .children(cards);
        div()
            .h(dp(reading.height()))
            .w_full()
            .pt(dp(TOP))
            .px(dp(24.))
            .flex()
            .map(|it| {
                if reading.is_wide {
                    it.gap(dp(48.))
                } else {
                    it.flex_col()
                }
            })
            .children(facts)
            .child(meanwhile)
    }

    fn card(&self, symbol: IconName, name: &'static str, act: Act, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let say = |part: &str| t!(format!("welcome.reading.{name}{part}")).into_owned();
        let go = Button::new(name, say("_go")).on_click(cx.listener(move |this, _, _, cx| {
            this.session.update(cx, act);
        }));
        div()
            .h(dp(CARD))
            .flex()
            .items_center()
            .gap(dp(14.))
            .border_t_1()
            .border_color(palette.border)
            .child(icon(symbol, dp(16.), palette.ink))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(say("")),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(palette.muted)
                            .child(say("_more")),
                    ),
            )
            .child(if name == "tour" { go } else { go.quiet() })
    }

    /// How much of the unread mail is here.
    pub(super) fn progress(&self, cx: &Context<Self>) -> Option<(String, Div)> {
        let session = self.session.read(cx);
        let total = session.unread_mail();
        if !session.is_reading_old_mail() || total == 0 {
            return None;
        }
        let here: u64 = session.attention.board.unread.total.values().sum();
        let here = here.min(total);
        let (read, all) = (grouped(here), grouped(total));
        let words = t!("welcome.reading.count", read = read, total = all).into_owned();
        let share = (here as f64 / total as f64) as f32;
        let palette = Palette::of(cx);
        let bar = div()
            .mx(dp(24.))
            .h(dp(4.))
            .flex_none()
            .rounded(px(2.))
            .bg(palette.selected)
            .child(
                div()
                    .h_full()
                    .w(relative(share))
                    .rounded(px(2.))
                    .bg(palette.accent),
            );
        Some((words, bar))
    }
}

fn column() -> Div {
    div().flex_1().min_w_0().max_w(dp(632.))
}
