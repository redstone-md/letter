use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*};
use letter_import::ImportService;
use rust_i18n::t;

use super::AccountForm;
use crate::shared::{
    palette::Palette,
    ui::{Button, IconName, TypeScale, dp, section_title},
};

impl AccountForm {
    /// Other clients keep their accounts in files, some of them large.
    fn scan(&self, cx: &mut Context<Self>) {
        let scanning = cx.background_spawn(async { ImportService::default().scan() });
        cx.spawn(async move |form, cx| {
            let found = scanning.await;
            form.update(cx, |form, cx| {
                form.found = found;
                form.has_scanned = true;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Accounts found in other mail clients. Choosing one fills the form.
pub(super) fn import_list(form: &AccountForm, cx: &Context<AccountForm>) -> Div {
    let palette = Palette::of(cx);
    let mut section = div()
        .pt(dp(16.))
        .flex()
        .flex_col()
        .gap(dp(8.))
        .border_t_1()
        .border_color(palette.border)
        .child(section_title(t!("import.title").into_owned(), cx))
        .child(
            div()
                .type_note()
                .text_color(palette.muted)
                .child(t!("import.hint").into_owned()),
        );
    if !form.has_scanned {
        return section.child(
            div().flex().child(
                Button::new("scan", t!("import.scan"))
                    .icon(IconName::Import)
                    .on_click(cx.listener(|this, _, _, cx| this.scan(cx))),
            ),
        );
    }
    if form.found.is_empty() {
        return section.child(t!("import.nothing").into_owned());
    }
    for (client, found) in form.found.iter().enumerate() {
        section = match found {
            Err(error) => section.child(div().text_color(palette.signal).child(error.to_string())),
            Ok(imported) => section
                .children(
                    imported
                        .accounts
                        .iter()
                        .enumerate()
                        .map(|(index, account)| {
                            let filled = account.clone();
                            div()
                                .flex()
                                .items_center()
                                .gap(dp(8.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(account.address.clone()),
                                        )
                                        .child(
                                            div()
                                                .type_note()
                                                .text_color(palette.muted)
                                                .child(imported.source),
                                        ),
                                )
                                .child(
                                    Button::new(
                                        SharedString::from(format!("use-{client}-{index}")),
                                        t!("import.use"),
                                    )
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| this.fill(&filled, cx)),
                                    ),
                                )
                        }),
                )
                .children(imported.skipped.iter().map(|skipped| {
                    div()
                        .type_note()
                        .text_color(palette.muted)
                        .child(t!("import.skipped", account = skipped).into_owned())
                })),
        };
    }
    section
}
