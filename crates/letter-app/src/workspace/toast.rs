use gpui::{AnimationExt, Context, Entity, FontWeight, Window, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::{Notice, Session},
    shared::{
        motion::{Presence, lively},
        palette::Palette,
        ui::{IconButton, IconName, icon},
    },
};

/// The latest notice, below the toolbar.
pub struct Toast {
    session: Entity<Session>,
    presence: Presence,
    /// Kept while the notice leaves.
    notice: Option<Notice>,
}

impl Toast {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |this, session, cx| {
            this.follow_session(&session, cx);
        })
        .detach();
        let mut toast = Self {
            session: session.clone(),
            presence: Presence::default(),
            notice: None,
        };
        toast.follow_session(&session, cx);
        toast
    }

    fn follow_session(&mut self, session: &Entity<Session>, cx: &mut Context<Self>) {
        let notice = session.read(cx).notice.clone();
        self.presence
            .set(notice.is_some(), |toast: &mut Self| &mut toast.presence, cx);
        if notice.is_some() {
            self.notice = notice;
        }
        cx.notify();
    }
}

impl Render for Toast {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let notice = self.notice.clone().filter(|_| self.presence.is_mounted());
        let is_open = self.presence.is_open();
        div().children(notice.map(|notice| {
            let (name, color) = if notice.is_error {
                (IconName::Alert, palette.signal)
            } else {
                (IconName::Check, palette.accent)
            };
            div()
                .relative()
                .occlude()
                .max_w(px(440.))
                .pl_3()
                .pr_1()
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(11.))
                .border_1()
                .border_color(palette.border)
                .bg(palette.surface)
                .shadow_lg()
                .child(icon(name, px(16.), color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(notice.text),
                )
                .child(
                    IconButton::new("dismiss-notice", IconName::Close, t!("action.close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.session.update(cx, Session::dismiss_notice);
                        })),
                )
                .with_spring("toast", lively(is_open).from(false), |toast, phase| {
                    toast
                        .opacity(phase.interpolate_clamped(0., 1.))
                        .top(phase.interpolate(px(-22.), px(0.)))
                })
        }))
    }
}
