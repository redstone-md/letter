use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px};
use rust_i18n::t;

use super::Workspace;
use crate::{
    areas,
    shared::{
        palette::Palette,
        ui::{TypeScale, dp, float_shadow},
    },
};

/// Where G leads, with the letter that follows it.
const PLACES: [(&str, &str); 7] = [
    ("N", "view.now"),
    ("M", "view.mail"),
    ("P", "view.messenger"),
    ("U", "place.unclear"),
    ("L", "place.later"),
    ("A", "view.accounts"),
    ("T", "keys.top"),
];

impl Workspace {
    /// The choices after G, until the next key.
    pub(super) fn go_panel(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let pending = window.pending_input_keystrokes()?;
        pending.first().filter(|stroke| stroke.key == "g")?;
        let palette = Palette::of(cx);
        let of_areas = areas::ALL
            .iter()
            .flat_map(|area| area.places().iter().copied());
        let places = PLACES.into_iter().chain(of_areas).map(|(key, place)| {
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .child(
                    div()
                        .w(dp(24.))
                        .h(dp(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(palette.border_strong)
                        .type_note()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(key),
                )
                .child(t!(place).into_owned())
        });
        let panel = div()
            .max_w_full()
            .px(dp(16.))
            .py(dp(10.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(16.))
            .rounded(px(10.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .child(
                div()
                    .text_color(palette.muted)
                    .child(format!("G, {}", t!("keys.then"))),
            )
            .children(places);
        Some(
            div()
                .absolute()
                .bottom_0()
                .w_full()
                .p(dp(20.))
                .flex()
                .justify_center()
                .child(panel)
                .into_any_element(),
        )
    }
}
