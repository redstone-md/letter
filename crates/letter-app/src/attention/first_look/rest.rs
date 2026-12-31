//! Everything else that is unread, and what the user decides about it.

use gpui::{AnyElement, App, Context, Div, Entity, StyleRefinement, Window, div, prelude::*};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::{super::links::TextLink, FirstLookPage};
use crate::{
    session::{FirstLook, Session},
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{Button, TypeScale, dp},
    },
};

/// What stands over the pile when the old mail does not count any more.
pub fn sunk_head(session: &Entity<Session>, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let old = {
        let session = session.read(cx);
        let accounts = session.accounts.iter().map(|account| &account.id);
        accounts.map(|id| session.old_mail(id)).sum()
    };
    let session = session.clone();
    let open = TextLink::new("open-older", t!("act.open"), move |_, _, cx| {
        session.update(cx, |session, cx| session.open_older_unread(None, cx));
    });
    div()
        .flex()
        .items_center()
        .gap(dp(10.))
        .child(
            div()
                .flex_none()
                .type_title()
                .text_color(palette.desk_text)
                .child(t!("first_look.before", count = grouped(old)).into_owned()),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(palette.desk_muted)
                .child(t!("first_look.before_hint").into_owned()),
        )
        .child(open.on_desk())
        .into_any_element()
}

/// Fewer mails are a number and no picture of a heap.
const A_PILE: u64 = 30;

/// The list goes first in a low window; from a common height on the pile is
/// high enough to be read as one.
fn room(stage: Option<FirstLook>, window: &Window) -> f32 {
    if stage == Some(FirstLook::Started) {
        // The pile has sunk, and one line is left of it.
        return 56.;
    }
    let height = window.viewport_size().height / window.rem_size() * 16.;
    (130. + (height - 760.) * 0.9).clamp(130., 270.)
}

impl FirstLookPage {
    pub(super) fn rest(&self, window: &Window, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let accounts = session.accounts.iter();
        let is_empty = accounts
            .clone()
            .all(|account| session.old_mail(&account.id) == 0);
        let area = div()
            .flex_1()
            .min_h(dp(room(session.first_look(), window)))
            .px(dp(24.))
            .pt(dp(8.))
            .overflow_hidden();
        let is_known = session.attention.is_read;
        let may_come = session.is_reading_old_mail() || !session.health.is_everything_read();
        if !is_known || is_empty && may_come {
            // Nothing is known of old mail yet.
            return area;
        }
        if is_empty {
            let words = t!("first_look.no_rest").into_owned();
            return area
                .type_heading()
                .text_color(Palette::of(cx).desk_text)
                .child(words);
        }
        let old: u64 = accounts.map(|account| session.old_mail(&account.id)).sum();
        let is_undecided = session.first_look() == Some(FirstLook::Undecided);
        if old < A_PILE && is_undecided {
            let words = t!("first_look.older_line", count = grouped(old)).into_owned();
            return area
                .type_heading()
                .text_color(Palette::of(cx).desk_text)
                .child(words);
        }
        let size = StyleRefinement::default().size_full();
        area.child(self.figure.pile.clone().cached(size))
    }

    pub(super) fn decision(&self, cx: &Context<Self>) -> Div {
        let act = |change: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(move |this, _, _, cx| this.session.update(cx, change))
        };
        let bar = div()
            .flex_none()
            .px(dp(24.))
            .py(dp(8.))
            .flex()
            .items_center()
            .gap(dp(16.))
            .text_color(Palette::of(cx).desk_text);
        let session = self.session.read(cx);
        let stage = session.first_look();
        // The setting up asks the same, and the line about it stands below.
        if session.unfinished_step() == Some(SetupStep::Start) {
            return div();
        }
        if stage != Some(FirstLook::Undecided) {
            // Everything counts already where it was kept.
            return bar
                .justify_end()
                .children((stage == Some(FirstLook::Started)).then(|| {
                    Button::new("take-back", t!("first_look.take_back"))
                        .large()
                        .on_desk()
                        .on_click(act(Session::count_everything_again))
                }))
                .child(
                    Button::new("to-work", t!("first_look.to_work"))
                        .large()
                        .primary()
                        .on_click(act(Session::leave_first_look)),
                );
        }
        bar.child(
            Button::new("start-today", t!("first_look.start"))
                .large()
                .primary()
                .on_click(act(Session::start_from_today)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(t!("first_look.start_hint").into_owned()),
        )
        .child(
            Button::new("keep-all", t!("first_look.keep"))
                .on_desk()
                .on_click(act(Session::keep_everything)),
        )
    }
}
