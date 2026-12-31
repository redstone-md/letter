//! The window while the first minutes lie over it: the same window without its
//! sidebar and its sheet.

use gpui::{AnyElement, App, Context, Window, div, prelude::*};

use super::{
    TITLE_BAR, Workspace,
    window_frame::{draggable, resize_grips, window_buttons},
};
use crate::shared::ui::dp;

impl Workspace {
    pub(super) fn first_minutes(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.clone();
        let close = move |window: &mut Window, cx: &mut App| {
            session.update(cx, |session, cx| session.close_window(window, cx));
        };
        let bar = draggable(div())
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(dp(TITLE_BAR))
            .flex()
            .items_center()
            .justify_end()
            .child(self.toast.clone())
            .children(window_buttons(window, close, cx));
        div()
            .relative()
            .size_full()
            .child(self.welcome.clone())
            .child(bar)
            .children(self.closing_question(cx))
            .children(self.losing_question(cx))
            .children(resize_grips(window))
            .into_any_element()
    }

    /// Where the keyboard goes when what had it is gone.
    pub(super) fn home_focus(&self, cx: &App) -> gpui::FocusHandle {
        if self.session.read(cx).welcome.layer.is_some() {
            self.welcome.read(cx).focus.clone()
        } else {
            self.focus.clone()
        }
    }
}
