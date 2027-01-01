use gpui::{AnyElement, App, Div, Entity, div, prelude::*, relative};
use rust_i18n::t;

use super::step::Step;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconName, dp, icon},
    },
};

/// Whether there is something to say on this page.
pub fn has_update_line(state: &Session) -> bool {
    let is_here = state.page.is_ground() && !state.shows_first_look();
    if !is_here || state.presence_line().is_some() {
        return false;
    }
    let is_offered = || {
        let step = Step::of(&state.updates, state.installation()?);
        step.filter(|_| state.updates.quiet_until.is_none())
    };
    state.updates.arrived.is_some() || is_offered().is_some()
}

/// One line at the lower edge of the window. It says that there is a newer
/// Letter and never stands in the way.
pub fn update_line(session: &Entity<Session>, cx: &App) -> Option<AnyElement> {
    let state = session.read(cx);
    if !has_update_line(state) {
        return None;
    }
    if state.updates.arrived.is_some() {
        return Some(arrival(session, cx));
    }
    let step = Step::of(&state.updates, state.installation()?)?;
    let buttons = step.acts.iter().map(|act| act.button(session, cx).small());
    let buttons = div()
        .flex()
        .flex_none()
        .gap(dp(8.))
        .children(buttons.collect::<Vec<_>>());
    if step.is_fault {
        let line = FaultLine::new(step.text).action(buttons);
        let line = div().px(dp(12.)).py(dp(8.)).flex_none().child(line);
        return Some(line.into_any_element());
    }
    let line = line(cx)
        .child(div().flex_1().min_w_0().child(step.text))
        .children(step.progress.map(|share| progress_bar(share, cx)))
        .child(buttons);
    Some(line.into_any_element())
}

fn arrival(session: &Entity<Session>, cx: &App) -> AnyElement {
    let arrived = session.read(cx).updates.arrived.as_ref();
    let version = arrived.map(|it| it.version.to_string()).unwrap_or_default();
    let has_notes = arrived.is_some_and(|it| !it.notes.trim().is_empty());
    let button = |id, label: String, act: fn(&mut Session, &mut gpui::Context<Session>)| {
        let session = session.clone();
        Button::new(id, label)
            .small()
            .on_click(move |_, _, cx| session.update(cx, act))
    };
    let news = has_notes.then(|| {
        button(
            "arrived-news",
            t!("updates.act.news").into_owned(),
            Session::show_arrived_news,
        )
    });
    let text = t!("updates.arrived", version = version).into_owned();
    line(cx)
        .child(div().flex_1().min_w_0().child(text))
        .children(news)
        .child(button(
            "arrived-close",
            t!("updates.act.fine").into_owned(),
            Session::close_arrival,
        ))
        .into_any_element()
}

fn line(cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .debug_selector(|| "update-line".into())
        .min_h(dp(44.))
        .px(dp(16.))
        .py(dp(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(8.))
        .border_t_1()
        .border_color(palette.border)
        .child(icon(IconName::Info, dp(16.), palette.ink))
}

pub(super) fn progress_bar(share: f32, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .w(dp(160.))
        .h(dp(4.))
        .flex_none()
        .rounded_full()
        .bg(palette.border)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded_full()
                .bg(palette.accent),
        )
}
