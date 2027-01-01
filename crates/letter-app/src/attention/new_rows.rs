//! The button for rows that came while a page was open.

use gpui::{App, ClickEvent, Entity, Stateful, Window, div, prelude::*};

use crate::{
    session::{Page, Session},
    shared::{
        plural::{grouped, plural},
        ui::{Button, IconName, TOOLTIP_DELAY, Tooltip, dp},
    },
};

/// It stands in the head of the page, which keeps its height. A case that
/// waits makes it the one coloured button there.
pub fn show_new(session: &Entity<Session>, cx: &App) -> Option<Stateful<gpui::Div>> {
    let state = session.read(cx);
    let count = state.unshown();
    let has_case = state.ground == Page::Now && state.unshown_cases().next().is_some();
    let session = session.clone();
    (count > 0).then(|| {
        new_button(count, false, has_case, move |_, _, cx| {
            session.update(cx, Session::lay_rows);
        })
        .debug_selector(|| "show-new".into())
    })
}

/// "Show 2 new", with the key that does the same. Without room for words it is
/// an arrow with the number.
pub fn new_button(
    count: usize,
    is_short: bool,
    is_pressing: bool,
    show: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<gpui::Div> {
    let words = plural("now.new", count as u64);
    let button = if is_short {
        let number = grouped(count as u64);
        Button::new("show-new", number).icon(IconName::ChevronUp)
    } else {
        Button::new("show-new", words.clone())
    };
    let button = button.named(words.clone()).small().on_click(show);
    let button = if is_pressing {
        button.primary()
    } else {
        button
    };
    div()
        .id("new-rows")
        .flex_none()
        .h(dp(28.))
        .tooltip_show_delay(TOOLTIP_DELAY)
        .tooltip(Tooltip::of(words, Some("G T".into())))
        .child(button)
}
