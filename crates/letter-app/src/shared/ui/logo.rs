use gpui::{App, Div, div, prelude::*, white};

use super::{
    icon::{IconName, icon},
    measure::dp,
};
use crate::shared::palette::Palette;

/// The envelope with its yellow corner.
pub fn logo(cx: &App) -> Div {
    let palette = Palette::of(cx);
    div().relative().w(dp(20.)).h(dp(16.)).flex_none().children(
        [
            (IconName::LogoPaper, white().opacity(0.96)),
            (IconName::LogoCorner, palette.sun),
            (IconName::LogoFlap, palette.desk),
        ]
        .map(|(layer, color)| icon(layer, dp(20.), color).absolute().inset_0().size_full()),
    )
}
