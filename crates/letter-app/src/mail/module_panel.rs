use gpui::{App, ClipboardItem, Entity, FontWeight, SharedString, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::{ModuleOutput, Session},
    shared::{
        palette::Palette,
        ui::{Button, IconButton, IconName, icon},
    },
};

/// A button for every action of every enabled module.
pub fn module_actions(session: &Entity<Session>, cx: &App) -> Vec<Button> {
    let modules = &session.read(cx).services.modules;
    modules
        .manifests()
        .into_iter()
        .filter(|manifest| modules.is_enabled(&manifest.id))
        .flat_map(|manifest| {
            let module = manifest.id;
            manifest
                .actions
                .into_iter()
                .map(move |action| (module.clone(), action))
        })
        .map(|(module, action)| {
            let session = session.clone();
            let id = SharedString::from(format!("{module}/{}", action.id));
            Button::new(id, action.title)
                .icon(IconName::Sparkles)
                .on_click(move |_, _, cx| {
                    session.update(cx, |session, cx| {
                        session.run_module(module.clone(), action.id.clone(), cx);
                    });
                })
        })
        .collect()
}

/// What a module answered, shown above the conversation.
pub fn module_panel(session: &Entity<Session>, cx: &App) -> Option<gpui::Div> {
    let palette = Palette::of(cx);
    let (title, text) = match session.read(cx).module_output.as_ref()? {
        ModuleOutput::Running(title) => (title.clone(), None),
        ModuleOutput::Text { title, text } => (title.clone(), Some(text.clone())),
        ModuleOutput::Reply(_) => return None,
    };
    let copied = text.clone();
    let session = session.clone();
    Some(
        div()
            .flex_none()
            .mx_5()
            .mt_4()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .rounded(px(9.))
            .bg(palette.raised)
            .border_1()
            .border_color(palette.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(IconName::Sparkles, px(15.), palette.accent))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(copied.map(|text| {
                        IconButton::new("copy-output", IconName::Copy, t!("action.copy")).on_click(
                            move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                            },
                        )
                    }))
                    .child(
                        IconButton::new("close-output", IconName::Close, t!("action.close"))
                            .on_click(move |_, _, cx| {
                                session.update(cx, Session::close_module_output);
                            }),
                    ),
            )
            .child(match text {
                Some(text) => div().child(text),
                None => div()
                    .text_color(palette.muted)
                    .child(t!("modules.running").into_owned()),
            }),
    )
}
