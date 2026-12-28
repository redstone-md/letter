use std::time::Duration;

use gpui::{AnimationExt, AnyElement, Context, div, prelude::*, px};

use super::Workspace;
use crate::{
    session::{Page, Session},
    shared::{
        motion::{enter, snappy, soft},
        palette::Palette,
    },
};

impl Workspace {
    pub(super) fn page(&self, cx: &Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let (index, content): (usize, _) = match session.page {
            Page::AddAccount => (0, self.accounts.clone().into_any_element()),
            Page::Settings => (1, self.settings.clone().into_any_element()),
            // The composer floats above the mail.
            Page::Mail | Page::Compose if session.is_messenger() => (2, self.messenger(cx)),
            Page::Mail | Page::Compose => (3, self.mail(cx)),
        };
        enter(
            div().size_full().child(content),
            ("page", index),
            Duration::ZERO,
            10.,
        )
        .into_any_element()
    }

    fn messenger(&self, cx: &Context<Self>) -> AnyElement {
        self.beside_list(self.chat.clone().into_any_element(), cx)
    }

    fn mail(&self, cx: &Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        if !session.is_wide() {
            return self.beside_list(self.reader.clone().into_any_element(), cx);
        }
        let is_reading = session.mail.is_reading;
        let reader = session.mail.selected.is_some().then(|| {
            div()
                .absolute()
                .top_0()
                .size_full()
                .occlude()
                .bg(Palette::of(cx).surface)
                .child(self.reader.clone())
                .with_spring("reader", snappy(is_reading).from(false), |reader, phase| {
                    reader
                        .opacity(phase.interpolate_clamped(0., 1.))
                        .left(phase.interpolate(px(56.), px(0.)))
                })
        });
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(self.list.clone())
            .children(reader)
            .into_any_element()
    }

    fn beside_list(&self, conversation: AnyElement, cx: &Context<Self>) -> AnyElement {
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .w(px(350.))
                    .h_full()
                    .flex_none()
                    .border_r_1()
                    .border_color(Palette::of(cx).border)
                    .child(self.list.clone()),
            )
            .child(div().flex_1().h_full().min_w_0().child(conversation))
            .into_any_element()
    }

    /// The composer on a sheet, with the mail dimmed behind it.
    pub(super) fn compose_sheet(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let is_open = self.composing.is_open();
        self.composing.is_mounted().then(|| {
            div()
                .id("compose-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .p_6()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::black().opacity(0.38))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update(cx, Session::show_home);
                }))
                .child(
                    div()
                        .id("compose-sheet")
                        .relative()
                        .w(px(720.))
                        .h(px(600.))
                        .max_w_full()
                        .max_h_full()
                        .occlude()
                        .rounded(px(16.))
                        .bg(palette.surface)
                        .shadow_xl()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(self.composer.clone())
                        .with_spring("rise", soft(is_open).from(false), |sheet, phase| {
                            sheet.top(phase.interpolate(px(48.), px(0.)))
                        }),
                )
                .with_spring("dim", snappy(is_open).from(false), |scrim, phase| {
                    scrim.opacity(phase.interpolate_clamped(0., 1.))
                })
                .into_any_element()
        })
    }
}
