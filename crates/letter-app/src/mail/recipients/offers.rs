//! Whom the address book knows for what is typed so far.

use gpui::{Context, div, prelude::*, px};
use letter_mail::People;
use rust_i18n::t;

use super::RecipientField;
use crate::shared::{
    palette::Palette,
    ui::{TextFieldEvent, TypeScale, dp, float_shadow},
};

/// More would be a list to read.
const OFFERED: usize = 6;

impl RecipientField {
    pub(super) fn look_up(&mut self, cx: &mut Context<Self>) {
        let typed = self.typing(cx).to_owned();
        let session = self.session.read(cx);
        let first = || session.accounts.first().map(|account| account.id.clone());
        let account = self.account.clone().or_else(first);
        let Some(account) = account.filter(|_| !typed.is_empty()) else {
            self.offered.clear();
            self.looking = gpui::Task::ready(());
            return;
        };
        let own = session.own_like(&typed);
        let work = session.services.work.clone();
        let asked = typed.clone();
        let search = cx.background_spawn(async move {
            // Those in the field already are left out below.
            work.complete(&asked, &account, OFFERED * 2)
        });
        self.looking = cx.spawn(async move |this, cx| {
            let found = search.await;
            this.update(cx, |this, cx| {
                let found = found.unwrap_or_else(|error| {
                    tracing::warn!(%error, "the address book does not answer");
                    Vec::new()
                });
                let is_new = |email: &str| !this.people.iter().any(|person| person.is(email));
                let mut found: Vec<_> = found.into_iter().map(|it| it.address).collect();
                // Other people come first, and one own address has a place.
                for own in own {
                    if !found.iter().any(|it| it.is(&own.email)) {
                        found.insert(found.len().min(OFFERED - 1), own);
                    }
                }
                let is_complete = found.iter().any(|it| it.is(&typed));
                let offered = found.into_iter().filter(|it| is_new(&it.email));
                this.offered = if is_complete {
                    Vec::new()
                } else {
                    offered.take(OFFERED).collect()
                };
                this.chosen = 0;
                cx.notify();
            })
            .ok();
        });
    }

    pub(super) fn take(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(person) = self.offered.get(index) else {
            return;
        };
        self.take_in(vec![person.clone()]);
        self.offered.clear();
        self.field.update(cx, |field, cx| field.set_text("", cx));
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    pub(super) fn step(&mut self, is_down: bool, cx: &mut Context<Self>) {
        let count = self.offered.len().max(1);
        let by = if is_down { 1 } else { count - 1 };
        self.chosen = (self.chosen + by) % count;
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn offers(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let rows = self.offered.iter().enumerate().map(|(index, address)| {
            let is_chosen = index == self.chosen;
            let has_name = !address.name.is_empty() && !address.is(&address.name);
            div()
                .id(("person", index))
                .role(gpui::Role::ListBoxOption)
                .aria_selected(is_chosen)
                .aria_label(address.typed())
                .h(dp(32.))
                .px(dp(10.))
                .flex()
                .items_center()
                .gap(dp(8.))
                .cursor_pointer()
                .when(is_chosen, |row| row.bg(palette.selected))
                .hover(|style| style.bg(palette.hover))
                // Before the field loses the keyboard and makes a chip of the
                // letters that were typed.
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        window.prevent_default();
                        this.take(index, cx);
                    }),
                )
                .when(has_name, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .max_w(dp(240.))
                            .truncate()
                            .child(address.name.clone()),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(palette.muted)
                        .child(address.email.clone()),
                )
        });
        let rows: Vec<_> = rows.collect();
        let board = &self.session.read(cx).attention.board;
        let is_reading = board.read_back_to.is_some();
        let list = div()
            .absolute()
            .top_full()
            .mt(dp(4.))
            .left_0()
            .right_0()
            .max_w(dp(560.))
            .occlude()
            .py(dp(4.))
            .rounded(px(7.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .children(rows)
            .when(is_reading, |this| {
                this.child(
                    div()
                        .px(dp(10.))
                        .py(dp(4.))
                        .type_note()
                        .text_color(palette.muted)
                        .child(t!("recipients.more_later").into_owned()),
                )
            });
        gpui::deferred(list).with_priority(2)
    }
}
