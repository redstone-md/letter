//! A mailbox is connected: its stamp lands on the page and is cancelled.

use std::time::Duration;

use chrono::Local;
use gpui::{
    Animation, AnimationExt, App, Bounds, Context, Div, FontWeight, Hsla, PathBuilder, Pixels,
    Point, Window, canvas, div, ease_out_quint, point, prelude::*, px,
};
use rust_i18n::t;

use super::{
    MailPage, Welcome,
    frame::{Page, heading},
};
use crate::{
    accounts::account_stamp,
    shared::{
        palette::Palette,
        ui::{TallStamp, TypeScale, dp},
    },
};

const LANDING: Duration = Duration::from_millis(180);
/// The postmark follows when the stamp lies.
const CANCELLING: Duration = Duration::from_millis(360);
const WAIT: f32 = 220. / 360.;

impl Welcome {
    pub(super) fn joined_title(&self, cx: &App) -> String {
        let account = self
            .joined
            .as_ref()
            .and_then(|id| self.session.read(cx).account(id));
        let service = account.and_then(letter_accounts::MailProvider::of_account);
        match service {
            Some(service) => t!("welcome.joined.title", service = service.name).into_owned(),
            None => t!("welcome.joined.title_plain").into_owned(),
        }
    }

    pub(super) fn joined(&self, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let id = self.joined.as_ref();
        let account = id.and_then(|id| session.account(id));
        let cannot_send = id.and_then(|id| session.cannot_send.get(id).map(|it| it.short.clone()));
        let stamp = account.map(|account| {
            let letters = account_stamp(session, &account.id, 88.).map(|it| it.letters());
            TallStamp::new(
                letters.unwrap_or_default(),
                account.stamp.color(),
                88.,
                108.,
            )
        });
        let landing = Animation::new(LANDING).with_easing(ease_out_quint());
        let stamp =
            div()
                .relative()
                .children(stamp)
                .with_animation("stamp", landing, |stamp, share| {
                    stamp.top(dp(-14. * (1. - share))).opacity(share)
                });
        let cancelling = Animation::new(CANCELLING);
        let mark = postmark(cx).with_animation("postmark", cancelling, |mark, share| {
            mark.opacity(((share - WAIT) / (1. - WAIT)).clamp(0., 1.))
        });
        let content = div()
            .pt(dp(72.))
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .child(div().relative().child(stamp).child(mark))
            .child(
                div()
                    .id("joined")
                    .role(gpui::Role::Alert)
                    .mt(dp(28.))
                    .child(heading(self.joined_title(cx), None, cx)),
            )
            .children(account.map(|account| {
                div()
                    .mt(dp(8.))
                    .text_color(palette.muted)
                    .child(account.address.clone())
            }))
            .children(cannot_send.map(|words| {
                div()
                    .mt(dp(4.))
                    .max_w(dp(560.))
                    .text_color(palette.signal)
                    .child(words)
            }))
            .child(
                div()
                    .mt(dp(4.))
                    .text_color(palette.muted)
                    .child(t!("welcome.joined.hint").into_owned()),
            );
        Page::new(content)
            .out(t!("welcome.joined.more").into_owned(), |this, _, cx| {
                this.show_page(MailPage::Where, cx);
            })
            .next(t!("welcome.setup.next").into_owned(), true)
    }
}

/// Two rings with the date and four waves, as a post office cancels a stamp.
fn postmark(cx: &App) -> Div {
    let ink = Palette::of(cx).ink;
    let shape = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint_mark(bounds, ink, window),
    );
    div()
        .absolute()
        .left(dp(62.))
        .top(dp(-30.))
        .w(dp(210.))
        .h(dp(96.))
        .child(shape.absolute().inset_0().size_full())
        .child(
            div()
                .absolute()
                .left_0()
                .top(dp(32.))
                .w(dp(96.))
                .flex()
                .flex_col()
                .items_center()
                .type_note()
                .text_color(ink)
                .font_weight(FontWeight::SEMIBOLD)
                .child(Local::now().format("%d.%m").to_string())
                .child("Letter"),
        )
}

fn paint_mark(bounds: Bounds<Pixels>, ink: Hsla, window: &mut Window) {
    let unit = bounds.size.width.as_f32() / 210.;
    // It is never quite straight.
    let (sin, cos) = (-8_f32).to_radians().sin_cos();
    let place = |x: f32, y: f32| -> Point<Pixels> {
        let (x, y) = (x - 48., y - 48.);
        let turned = (x * cos - y * sin + 48., x * sin + y * cos + 48.);
        bounds.origin + point(px(turned.0 * unit), px(turned.1 * unit))
    };
    let mut path = PathBuilder::stroke(px(2. * unit));
    for radius in [44., 30.] {
        let radii = point(px(radius * unit), px(radius * unit));
        path.move_to(place(48. - radius, 48.));
        path.arc_to(radii, px(0.), false, true, place(48. + radius, 48.));
        path.arc_to(radii, px(0.), false, true, place(48. - radius, 48.));
    }
    for wave in 0..4 {
        let y = 27. + wave as f32 * 14.;
        path.move_to(place(96., y));
        for half in 0..4 {
            let x = 96. + half as f32 * 28.;
            let swing = if half % 2 == 0 { -9. } else { 9. };
            path.curve_to(place(x + 28., y), place(x + 14., y + swing));
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, ink);
    }
}
