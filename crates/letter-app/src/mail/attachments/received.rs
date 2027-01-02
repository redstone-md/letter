use gpui::{App, Div, Entity, FontWeight, SharedString, div, prelude::*, px};
use letter_mail::Message;
use rust_i18n::t;

use super::{icon_for, size_label};
use crate::{
    mail::reader_area::SaveAs,
    session::{Part, Session, is_program, not_answered},
    shared::{
        palette::Palette,
        ui::{Button, IconButton, IconName, TypeScale, Working, dp, icon, inner_ring},
    },
};

/// The files of a message: a click hands one to `open`, the arrow saves it.
/// Signatures only prove who wrote it and are left out.
pub fn received_files(
    message: &Message,
    session: &Entity<Session>,
    open: impl Fn(usize, &str, &mut App) + Clone + 'static,
    cx: &App,
) -> Option<Div> {
    let palette = Palette::of(cx);
    let downloads = &session.read(cx).mail.downloading;
    let fetched = downloads.of(message.id);
    let is_downloading = fetched.is_some();
    let is_silent = fetched.is_some_and(|it| it.is_silent);
    let coming = fetched.map(|it| match is_silent {
        true => not_answered(&it.words()),
        false => it.words(),
    });
    let is_whole = downloads.has(message.id, Part::Whole);
    let listed = message.attachments.iter().enumerate();
    let listed: Vec<_> = listed
        .filter(|(_, file)| !file.is_signature())
        .map(|(index, _)| index)
        .collect();
    if listed.is_empty() && !message.state.is_partial() {
        return None;
    }
    let files = listed
        .iter()
        .map(|index| file(message, *index, session, open.clone(), cx));
    let save_all = (listed.len() > 1 && !message.state.is_partial()).then(|| {
        let (session, all) = (session.clone(), message.clone());
        let id = SharedString::from(format!("save-all-{}", message.id.0));
        Button::new(id, t!("attachment.save_all"))
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.save_all_attachments(&all, cx));
            })
    });
    let load_rest = (message.state.is_partial() && !is_downloading).then(|| {
        let (session, partial) = (session.clone(), message.clone());
        let id = SharedString::from(format!("load-rest-{}", message.id.0));
        Button::new(id, t!("attachment.load_rest"))
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                session.update(cx, |session, cx| session.complete(&partial, cx));
            })
    });
    Some(
        div()
            .pt_3()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(files)
            .children(save_all)
            .children(load_rest)
            .children(coming.map(|words| {
                // Otherwise the mark stands on the file itself.
                if !is_whole {
                    let words = div().type_note().text_color(palette.muted).child(words);
                    return words.into_any_element();
                }
                let sign = Working::new(("downloading", message.id.0 as u64), words);
                let sign = match is_silent {
                    true => sign.standing(),
                    false => sign.patient(),
                };
                sign.into_any_element()
            })),
    )
}

fn file(
    message: &Message,
    index: usize,
    session: &Entity<Session>,
    open: impl Fn(usize, &str, &mut App) + 'static,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let attachment = &message.attachments[index];
    let id = |action| SharedString::from(format!("{action}-{}-{index}", message.id.0));
    let name_of_file = attachment.name.clone();
    let save = {
        let (session, message) = (session.clone(), message.clone());
        move |cx: &mut App| {
            session.update(cx, |session, cx| {
                session.save_attachment(&message, index, cx)
            });
        }
    };
    let save_by_key = save.clone();
    // Of a message known in part, the size is not known either.
    let size = (!message.state.is_partial()).then(|| size_label(attachment.size));
    let (name, color) = if is_program(&attachment.name) {
        (IconName::Alert, palette.signal)
    } else {
        (icon_for(&attachment.name), palette.ink)
    };
    let downloads = &session.read(cx).mail.downloading;
    let is_silent = downloads.of(message.id).is_some_and(|it| it.is_silent);
    let is_coming = downloads.has(message.id, Part::File(index)) && !is_silent;
    let sign = Working::new(id("fetching"), t!("attachment.downloading"))
        .silent_words()
        .in_place_of(is_coming, icon(name, dp(16.), color));
    div()
        // Nearer than the one of the whole mail.
        .on_action(move |_: &SaveAs, _, cx| save_by_key(cx))
        .max_w_full()
        .h(dp(36.))
        .pr(dp(2.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .border_1()
        .border_color(palette.border_strong)
        .type_body()
        .child(
            div()
                .id(id("open"))
                .role(gpui::Role::Button)
                .aria_label(t!("attachment.open", name = attachment.name).into_owned())
                .h_full()
                .min_w_0()
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(6.))
                .tab_index(0)
                .hover(|style| style.bg(palette.hover))
                .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                .on_click(move |_, _, cx| open(index, &name_of_file, cx))
                .child(sign)
                .child(
                    div()
                        .min_w_0()
                        .max_w(px(260.))
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(attachment.name.clone()),
                )
                .children(size.map(|size| {
                    div()
                        .flex_none()
                        .type_note()
                        .text_color(palette.muted)
                        .child(size)
                })),
        )
        .child(
            IconButton::new(id("save"), IconName::Download, t!("attachment.save"))
                .on_click(move |_, _, cx| save(cx)),
        )
}
