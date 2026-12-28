use gpui::{Context, Div, Focusable, Window, deferred, div, prelude::*, px};
use letter_mail::Person;
use rust_i18n::t;

use super::{CardEvent, PersonCard};
use crate::{
    attention::TextLink,
    shared::{
        palette::Palette,
        ui::{Button, TypeScale, dp, float_shadow, text_field::Submit},
    },
    workspace::Dismiss,
};

impl PersonCard {
    fn addresses(&self, person: &Person, cx: &Context<Self>) -> Div {
        let is_several = person.addresses.len() > 1;
        let id = person.id;
        let rows = person.addresses.iter().enumerate().map(|(index, own)| {
            let email = own.email.clone();
            let part = is_several.then(|| {
                TextLink::new(
                    ("separate", index),
                    t!("recipients.separate"),
                    cx.listener(move |this, _, _, cx| this.separate(id, email.clone(), cx)),
                )
            });
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .child(div().flex_1().min_w_0().truncate().child(own.email.clone()))
                .children(part)
        });
        div().flex().flex_col().gap(dp(4.)).children(rows)
    }

    fn joining(&self, person: &Person, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let id = person.id;
        let rows = self.others.iter().enumerate().map(|(index, other)| {
            let chosen = other.clone();
            div()
                .id(("same-person", index))
                .role(gpui::Role::Button)
                .aria_label(other.address.typed())
                .h(dp(28.))
                .px(dp(8.))
                .flex()
                .items_center()
                .rounded(px(5.))
                .cursor_pointer()
                // Enter takes it.
                .when(index == 0, |row| row.bg(palette.selected))
                .hover(|style| style.bg(palette.hover))
                .tab_index(0)
                .on_click(cx.listener(move |this, _, _, cx| this.merge(id, &chosen, cx)))
                .child(div().truncate().child(other.address.typed()))
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(2.))
            .child(self.other.clone())
            .children(rows)
    }
}

impl Render for PersonCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let person = self.person.as_ref();
        let addresses = person.map(|person| self.addresses(person, cx));
        let joining = person.map(|person| self.joining(person, cx));
        let save = Button::new("save-name", t!("recipients.rename"))
            .small()
            .on_click(cx.listener(|this, _, _, cx| this.rename(cx)));
        let forget = person.map(|_| {
            TextLink::new(
                "forget-person",
                t!("recipients.forget"),
                cx.listener(|this, _, _, cx| this.forget(cx)),
            )
        });
        let remove = TextLink::new(
            "remove-recipient",
            t!("recipients.take_out"),
            cx.listener(|_, _, _, cx| cx.emit(CardEvent::Removed)),
        );
        let is_naming = self.name.focus_handle(cx);
        let card = div()
            .id("person-card")
            .key_context("PersonCard")
            .absolute()
            .top_full()
            .mt(dp(4.))
            .left_0()
            .w(dp(400.))
            .max_w_full()
            .occlude()
            .p(dp(12.))
            .flex()
            .flex_col()
            .gap(dp(10.))
            .rounded(px(10.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .capture_action(cx.listener(move |this, _: &Submit, window, cx| {
                if is_naming.is_focused(window) {
                    this.rename(cx);
                    cx.stop_propagation();
                } else if this.other.focus_handle(cx).is_focused(window) {
                    this.merge_first(cx);
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(CardEvent::Closed)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(CardEvent::Closed)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(div().flex_1().min_w_0().child(self.name.clone()))
                    .child(save),
            )
            .map(|card| match addresses {
                Some(addresses) => card.child(addresses).children(joining),
                None => card
                    .child(div().truncate().child(self.address.email.clone()))
                    .child(
                        div()
                            .type_note()
                            .text_color(palette.muted)
                            .child(t!("recipients.new").into_owned()),
                    ),
            })
            .child(div().flex().gap(dp(16.)).child(remove).children(forget));
        deferred(card).with_priority(1)
    }
}
