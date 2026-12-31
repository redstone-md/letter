use chrono::Utc;
use gpui::{App, Context, Div, Window, div, prelude::*, relative};
use rust_i18n::t;

use super::{
    Workspace,
    window_frame::{draggable, window_buttons},
};
use crate::shared::{dates::DateLabel, palette::Palette, ui::dp};

pub const TITLE_BAR: f32 = 40.;

impl Workspace {
    /// "Monday, 28 December, first look", in place of the head of Now.
    fn first_look_title(&self, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let is_shown = session.shows_first_look() && !session.mail.is_reading;
        is_shown.then(|| {
            let day = DateLabel::new(Utc::now()).long_day();
            div()
                .truncate()
                .text_color(Palette::of(cx).desk_muted)
                .child(t!("first_look.first_run", day = day).into_owned())
        })
    }

    /// Nobody shall take the invented mail for real mail.
    fn example_words(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        // An answer to the last action needs the room more.
        let has_room =
            session.notice.is_none() || window.viewport_size().width > window.rem_size() * 81.;
        (session.is_example() && has_room).then(|| {
            div()
                .min_w_0()
                .truncate()
                .text_color(Palette::of(cx).desk_muted)
                .child(t!("welcome.tour.sample").into_owned())
        })
    }

    /// The strip above the sheet: what must not be missed, the answer to the
    /// last action, and the window's own buttons.
    pub(super) fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let session = self.session.clone();
        let close = move |window: &mut Window, cx: &mut App| {
            session.update(cx, |session, cx| session.close_window(window, cx));
        };
        draggable(div())
            .h(dp(TITLE_BAR))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .child(
                div()
                    .flex_1()
                    // A long answer must not push out what is urgent.
                    .min_w(relative(0.4))
                    .overflow_hidden()
                    // One of them: the strip has the height of one line.
                    .map(|this| match self.safety_line(cx) {
                        Some(line) => this.child(line),
                        None => this.children(self.first_look_title(cx)),
                    }),
            )
            .children(self.example_words(window, cx))
            .child(div().min_w_0().child(self.toast.clone()))
            .children(window_buttons(window, close, cx))
    }
}
