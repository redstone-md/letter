use gpui::{App, Context, Div, Window, div, prelude::*, relative};

use super::{
    Workspace,
    window_frame::{draggable, window_buttons},
};
use crate::shared::ui::dp;

pub const TITLE_BAR: f32 = 40.;

impl Workspace {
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
                    .children(self.safety_line(cx)),
            )
            .child(div().min_w_0().child(self.toast.clone()))
            .children(window_buttons(window, close, cx))
    }
}
