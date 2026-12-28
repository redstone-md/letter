use gpui::{Context, Div, Window, div, prelude::*, px};
use rust_i18n::t;

use super::{DesignedLetter, KEY_CONTEXT, LetterEvent};
use crate::shared::{
    palette::Palette,
    ui::{Button, IconName, TypeScale, dp, icon},
};

impl DesignedLetter {
    fn pictures_notice(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div()
            .mb_3()
            .pl_3()
            .pr_2()
            .py_2()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .rounded(px(7.))
            .bg(palette.raised)
            .child(icon(IconName::Image, dp(16.), palette.ink))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .type_body()
                    .child(t!("pictures.hidden").into_owned()),
            )
            .child(
                Button::new("show-pictures", t!("pictures.show"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(LetterEvent::ShowPictures))),
            )
            .when(self.can_trust, |this| {
                this.child(
                    Button::new("trust-sender", t!("pictures.trust"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(LetterEvent::TrustSender))),
                )
            })
    }
}

impl Render for DesignedLetter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let page = div()
            .id("page")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::copy))
            .w_full()
            .h(px(self.height))
            .child(self.canvas(cx));
        div()
            .w_full()
            .when(self.blocked > 0, |this| {
                this.child(self.pictures_notice(cx))
            })
            .child(page)
            .when(self.hides_quotes, |this| {
                this.child(
                    div().pt_2().flex().child(
                        Button::new("show-quotes", "•••")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(LetterEvent::ShowQuotes))),
                    ),
                )
            })
            .text_color(palette.text)
    }
}
