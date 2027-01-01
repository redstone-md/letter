//! What the list of Mail shows when it is the answer to a search.

use gpui::{App, ClickEvent, Div, Entity, Window, div, prelude::*, px};
use letter_mail::SearchQuery;
use rust_i18n::t;

use super::{
    asking::server_line,
    chip_view::removable_chip,
    chips::{chip_label, without},
};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, TypeScale, Working, dp, icon, inner_ring},
    },
};

/// The words and the chips of the search. A click on them opens the command
/// field again; a chip leaves with one press.
pub fn search_line(session: &Entity<Session>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let text = state.mail.query.clone();
    let (query, _) = SearchQuery::parse(&text, &state.accounts);
    let words = query.words.join(" ");
    let chips = SearchQuery::chips_in(&text, &state.accounts)
        .into_iter()
        .enumerate()
        .map(|(index, (at, chip))| {
            let label = chip_label(&chip, state);
            let (rest, session) = (without(&text, at), session.clone());
            let remove = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                session.update(cx, |session, cx| session.search(&rest, cx));
            };
            removable_chip(("query-chip", index), label, remove, cx)
        })
        .collect::<Vec<_>>();
    let (editing, ending) = (session.clone(), session.clone());
    let below = server_line(session, cx);
    // Where nothing stands in the list, the place of the rows says it.
    let is_coming = state.is_list_coming() && !state.are_rows_gone();
    let line = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(dp(6.))
        .py(dp(8.))
        .child(
            div()
                .id("query")
                .role(gpui::Role::Button)
                .aria_label(t!("command.change").into_owned())
                .h(dp(28.))
                .max_w_full()
                .px(dp(8.))
                .ml(dp(-8.))
                .flex()
                .items_center()
                .gap(dp(8.))
                .rounded(px(7.))
                .hover(|style| style.bg(palette.hover))
                .tab_index(0)
                .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                .on_click(move |_, _, cx| editing.update(cx, Session::search_here))
                .child(
                    Working::new("list-searching", t!("command.searching"))
                        .silent_words()
                        .in_place_of(is_coming, icon(IconName::Search, dp(16.), palette.muted)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .type_heading()
                        .child(if words.is_empty() {
                            t!("list.found").into_owned()
                        } else {
                            words
                        }),
                ),
        )
        .children(chips)
        .child(
            IconButton::new("end-search", IconName::Close, t!("command.clear"))
                .key("Esc")
                .on_click(move |_, _, cx| {
                    ending.update(cx, Session::end_search);
                }),
        );
    div().flex().flex_col().child(line).children(below)
}
