use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px};
use letter_import::ImportService;
use rust_i18n::t;

use super::AccountForm;
use crate::shared::{
    palette::Palette,
    ui::{Button, IconName, section_title},
};

/// Accounts found in other mail clients. Choosing one fills the form.
pub(super) fn import_list(form: &AccountForm, cx: &Context<AccountForm>) -> Div {
    let palette = Palette::of(cx);
    let mut section = div()
        .pt_4()
        .flex()
        .flex_col()
        .gap_2()
        .border_t_1()
        .border_color(palette.border)
        .child(section_title(t!("import.title").into_owned(), cx))
        .child(
            div()
                .text_size(px(13.))
                .text_color(palette.muted)
                .child(t!("import.hint").into_owned()),
        );
    if !form.has_scanned {
        return section.child(
            div().flex().child(
                Button::new("scan", t!("import.scan"))
                    .icon(IconName::Import)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.found = ImportService::default().scan();
                        this.has_scanned = true;
                        cx.notify();
                    })),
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
                                .gap_2()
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
                                                .text_size(px(12.5))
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
                        .text_size(px(12.5))
                        .text_color(palette.muted)
                        .child(t!("import.skipped", account = skipped).into_owned())
                })),
        };
    }
    section
}
