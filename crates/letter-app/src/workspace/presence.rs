//! What the window says and asks about its own end and about alerts.

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use rust_i18n::t;

use super::Workspace;
use crate::{
    session::{Page, Session, presence::PresenceLine},
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconName, TypeScale, dp, float_shadow, icon},
    },
};

impl Workspace {
    /// One line at the lower edge of Now. That alerts do not work is said in the
    /// mail as well.
    pub(super) fn presence_line(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let line = session.presence_line()?;
        let is_fault = matches!(line, PresenceLine::AlertsFail(_));
        let is_here = session.page == Page::Now && session.first_look().is_none()
            || is_fault && session.page == Page::Mail;
        if !is_here || session.mail.is_reading {
            return None;
        }
        Some(match line {
            PresenceLine::AlertsFail(fault) => div()
                .px(dp(12.))
                .py(dp(8.))
                .flex_none()
                .child(
                    FaultLine::new(fault.words()).action(
                        Button::new("test-alert", t!("presence.test"))
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update(cx, Session::test_alert);
                            })),
                    ),
                )
                .into_any_element(),
            PresenceLine::WasItHeard => question(
                t!("presence.heard").into_owned(),
                [t!("presence.yes"), t!("presence.no_help")],
                Session::confirm_alerts,
                cx,
            ),
            PresenceLine::KeepWatching => question(
                t!("presence.keep_watching").into_owned(),
                [t!("presence.yes"), t!("presence.no")],
                Session::answer_keep_watching,
                cx,
            ),
        })
    }

    /// The question that comes with the first closing (section 12).
    pub(super) fn closing_question(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.session.read(cx).presence.is_closing {
            return None;
        }
        let palette = Palette::of(cx);
        let answer = |on: bool| {
            cx.listener(move |this: &mut Self, _, window: &mut Window, cx| {
                this.session.update(cx, |session, cx| {
                    session.answer_keep_watching(on, cx);
                    session.close_window(window, cx);
                });
            })
        };
        let sheet = div()
            .id("closing-sheet")
            .role(gpui::Role::Dialog)
            .aria_label(t!("presence.closing_title").into_owned())
            .occlude()
            .w(dp(460.))
            .max_w_full()
            .p(dp(24.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .rounded(px(12.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .type_heading()
                    .child(t!("presence.keep_watching").into_owned()),
            )
            .child(
                div()
                    .text_color(palette.muted)
                    .child(t!("presence.closing_hint").into_owned()),
            )
            .child(
                div()
                    .pt(dp(8.))
                    .flex()
                    .justify_end()
                    .gap(dp(8.))
                    .child(Button::new("stop-watching", t!("presence.no")).on_click(answer(false)))
                    .child(
                        Button::new("keep-watching", t!("presence.yes"))
                            .primary()
                            .on_click(answer(true)),
                    ),
            );
        let question = div()
            .id("closing-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .p(dp(24.))
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.scrim)
            .on_click(cx.listener(|this, _, _, cx| this.update(cx, Session::stay_open)))
            .child(sheet);
        Some(question.into_any_element())
    }
}

fn question(
    text: String,
    [yes, no]: [impl Into<gpui::SharedString>; 2],
    answer: fn(&mut Session, bool, &mut Context<Session>),
    cx: &Context<Workspace>,
) -> AnyElement {
    let palette = Palette::of(cx);
    let button = |id: &'static str, label: gpui::SharedString, is_yes: bool| {
        Button::new(id, label)
            .small()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.update(cx, |session, cx| answer(session, is_yes, cx));
            }))
    };
    div()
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
        .child(div().flex_1().min_w_0().child(text))
        .child(button("answer-yes", yes.into(), true))
        .child(button("answer-no", no.into(), false))
        .into_any_element()
}
