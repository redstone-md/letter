//! One line for each group.

use gpui::{
    AnyElement, App, Div, Entity, FontWeight, SharedString, Stateful, Window, div, prelude::*,
};
use letter_accounts::AccountId;
use rust_i18n::t;

use super::{
    bars::week,
    words::{standing_words, state_words},
};
use crate::{
    accounts::account_stamp,
    app::groups::{Newsletter, NoticeGroup, Standing},
    attention::quiet_preview::MakeQuiet,
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{Button, IconName, TypeScale, dp, icon, inner_ring},
    },
    workspace::StayVisible,
};

pub const ROW: f32 = 40.;
pub const HEAD: f32 = 32.;
const ROOM_FOR_BUTTONS: f32 = 230.;

/// Widths of the columns; the one with the title takes the rest.
#[derive(Debug, Clone, Copy)]
pub struct Widths {
    pub mark: f32,
    pub who: f32,
    pub state: f32,
    pub count: f32,
    /// How often a newsletter comes, and how much of it is opened.
    pub often: f32,
    pub opened: f32,
    pub bars: Option<f32>,
    pub decision: f32,
}

impl Widths {
    pub fn of(is_cramped: bool) -> Self {
        Self {
            mark: 40.,
            who: if is_cramped { 120. } else { 176. },
            state: if is_cramped { 200. } else { 250. },
            count: if is_cramped { 84. } else { 120. },
            often: if is_cramped { 110. } else { 140. },
            opened: if is_cramped { 170. } else { 210. },
            bars: (!is_cramped).then_some(90.),
            decision: if is_cramped { 150. } else { 236. },
        }
    }
}

pub fn cell(width: f32) -> Div {
    div().w(dp(width)).pr(dp(12.)).flex_none().truncate()
}

fn frame(id: SharedString, is_current: bool, window: &Window, cx: &App) -> Stateful<Div> {
    let palette = Palette::of(cx);
    div()
        .id(id)
        .role(gpui::Role::ListItem)
        .aria_selected(is_current)
        .w_full()
        .h(dp(ROW))
        .px(dp(12.))
        .flex()
        .items_center()
        .type_body()
        .border_b_1()
        .border_color(palette.border)
        .when(is_current, |row| {
            row.bg(palette.selected)
                .when(window.last_input_was_keyboard(), |row| {
                    row.shadow(inner_ring(palette.accent))
                })
        })
        .when(!is_current, |row| {
            row.hover(|style| style.bg(palette.hover))
        })
}

/// The keys S and Q as buttons where nothing is decided, else the decision. A
/// narrow window has room for the buttons below only.
fn decision(standing: &Standing, is_current: bool, width: f32, cx: &App) -> Div {
    let muted = Palette::of(cx).muted;
    let cell = cell(width).flex().items_center().gap(dp(6.));
    if is_current && width >= ROOM_FOR_BUTTONS && *standing == Standing::Undecided {
        return cell
            .child(
                Button::new("row-visible", t!("act.stay_visible"))
                    .key("S")
                    .small()
                    .on_click(|_, window, cx| {
                        cx.stop_propagation();
                        window.dispatch_action(Box::new(StayVisible), cx);
                    }),
            )
            .child(
                Button::new("row-quiet", t!("act.quiet"))
                    .key("Q")
                    .small()
                    .on_click(|_, window, cx| {
                        cx.stop_propagation();
                        window.dispatch_action(Box::new(MakeQuiet), cx);
                    }),
            );
    }
    let (symbol, words) = standing_words(standing);
    cell.text_color(muted)
        .children(symbol.map(|symbol| icon(symbol, dp(16.), muted)))
        .child(div().min_w_0().truncate().child(words))
}

/// Since when an account is not read; what is known of its things is old.
fn not_read_since(session: &Session, account: &AccountId) -> Option<String> {
    if session.health.is_read(account) {
        return None;
    }
    let last = session.health.mailbox(account)?.last_read();
    Some(match last {
        Some(at) => t!("groups.as_of", date = DateLabel::new(at).since()).into_owned(),
        None => t!("groups.never_read").into_owned(),
    })
}

/// The shape says as much as the colour.
fn mark(group: &NoticeGroup, is_old: bool, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    if is_old {
        let ring = div().size(dp(9.)).rounded_full().border_1();
        return ring.border_color(palette.muted).into_any_element();
    }
    if group.is_open() {
        return icon(IconName::Warning, dp(16.), palette.ink).into_any_element();
    }
    if group.state.is_some() {
        let dot = div().size(dp(7.)).rounded_full();
        return dot.bg(palette.quiet).into_any_element();
    }
    icon(IconName::Mail, dp(14.), palette.muted).into_any_element()
}

pub fn notice_row(
    session: &Entity<Session>,
    index: usize,
    group: &NoticeGroup,
    is_current: bool,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let widths = Widths::of(state.is_cramped);
    let old = not_read_since(state, &group.account);
    let mark = mark(group, old.is_some(), cx);
    let is_open = group.is_open() && old.is_none();
    let words = old.unwrap_or_else(|| state_words(group));
    let this_week = grouped(group.this_week().into());
    let label = format!(
        "{}, {}, {words}, {}",
        group.who,
        group.title,
        standing_words(&group.standing).1
    );
    let session = session.clone();
    frame(format!("notices {index}").into(), is_current, window, cx)
        .aria_label(label)
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.choose_group(index, cx));
        })
        .child(cell(widths.mark).flex().justify_center().child(mark))
        .child(cell(widths.who).child(group.who.clone()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr(dp(12.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(group.title.clone()),
        )
        .child(
            cell(widths.state)
                .when(!is_open, |cell| cell.text_color(palette.muted))
                .when(is_open, |cell| cell.font_weight(FontWeight::SEMIBOLD))
                .child(words),
        )
        .child(
            cell(widths.count)
                .text_color(palette.muted)
                .child(this_week),
        )
        .children(widths.bars.map(|width| {
            let bars = week(&group.days, palette.quiet, palette.border_strong);
            cell(width).child(bars)
        }))
        .child(decision(&group.standing, is_current, widths.decision, cx))
        .into_any_element()
}

pub fn newsletter_row(
    session: &Entity<Session>,
    index: usize,
    group: &Newsletter,
    is_current: bool,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let muted = Palette::of(cx).muted;
    let state = session.read(cx);
    let widths = Widths::of(state.is_cramped);
    let often = plural("groups.in_a_month", group.in_a_month().into());
    let (opened, all) = (grouped(group.opened.into()), grouped(group.mails.into()));
    let opened = t!("groups.opened", some = opened, all = all).into_owned();
    let label = format!(
        "{}, {often}, {opened}, {}",
        group.who,
        standing_words(&group.standing).1
    );
    let stamp = account_stamp(state, &group.account, 22.);
    let session = session.clone();
    frame(format!("newsletter {index}").into(), is_current, window, cx)
        .aria_label(label)
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.choose_group(index, cx));
        })
        .child(cell(widths.mark).flex().justify_center().child(icon(
            IconName::Newspaper,
            dp(16.),
            muted,
        )))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr(dp(12.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(group.who.clone()),
        )
        .child(div().pr(dp(12.)).flex_none().children(stamp))
        .child(cell(widths.often).text_color(muted).child(often))
        .child(cell(widths.opened).text_color(muted).child(opened))
        .child(decision(&group.standing, is_current, widths.decision, cx))
        .into_any_element()
}
