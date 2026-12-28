use gpui::{Context, Entity, FontWeight, Window, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{
        keys::shortcut,
        palette::Palette,
        ui::{IconButton, IconName, Tooltip, TypeScale, dp, icon, inner_ring},
    },
};

/// The answer to the last action, in the title bar, where it covers nothing.
pub struct Toast {
    session: Entity<Session>,
}

impl Toast {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

    fn undo_button(cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        div()
            .id("undo")
            .role(gpui::Role::Button)
            .aria_label(t!("act.undo").into_owned())
            .h(dp(26.))
            .px(dp(9.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .rounded(px(5.))
            .bg(gpui::white().opacity(0.11))
            .font_weight(FontWeight::MEDIUM)
            .hover(|style| style.bg(gpui::white().opacity(0.19)))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::undo);
            }))
            .child(t!("act.undo").into_owned())
            .child(
                div()
                    .type_note()
                    .font_weight(FontWeight::NORMAL)
                    .opacity(0.8)
                    .child(shortcut("Z")),
            )
    }
}

impl Render for Toast {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let notice = self.session.read(cx).notice.clone();
        div().min_w_0().children(notice.map(|notice| {
            let fault = notice
                .is_error
                .then(|| icon(IconName::Alert, dp(16.), palette.desk_signal));
            div()
                .id("toast")
                .role(gpui::Role::Status)
                .aria_label(notice.text.clone())
                .occlude()
                .max_w(px(640.))
                .min_h(dp(32.))
                .mr(dp(8.))
                .pl(dp(12.))
                .pr(dp(4.))
                .flex()
                .items_center()
                .gap(dp(8.))
                .rounded(px(7.))
                .bg(palette.note)
                .text_color(gpui::white())
                .type_body()
                // An error of a server may be longer than two lines.
                .when(notice.is_error, |this| {
                    this.tooltip(Tooltip::of(notice.text.clone(), None))
                })
                .children(fault)
                .child(
                    div()
                        .min_w_0()
                        // Two lines fit into the title bar.
                        .when(notice.text.chars().count() > 70, TypeScale::type_note)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(notice.text.clone()),
                )
                .when(notice.can_undo, |this| this.child(Self::undo_button(cx)))
                .child(
                    IconButton::new("dismiss-notice", IconName::Close, t!("action.close"))
                        .on_desk()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.session.update(cx, Session::dismiss_notice);
                        })),
                )
        }))
    }
}
