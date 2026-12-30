//! Saved replies in an editor: they come in at the cursor, and Tab leads from
//! one place to fill in to the next.

use std::rc::Rc;

use gpui::{App, AppContext as _, Context, Focusable, Window};
use letter_language::Language;
use letter_settings::{SavedReply, next_blank};
use rust_i18n::t;

use super::Editor;
use crate::{
    mail::questions::{Question, ReplyWanted},
    shared::{
        keys::shortcut,
        ui::{IconButton, IconName},
    },
};

/// The button beside those that format the text.
pub fn reply_button<T: Editor>(cx: &Context<T>) -> IconButton {
    IconButton::new("saved-replies", IconName::Bookmark, t!("replies.insert"))
        .key(shortcut("K"))
        .on_click(cx.listener(|this, _, _, cx| choose_reply(this, cx)))
}

/// Shows the saved replies for this letter.
pub fn choose_reply<T: Editor>(editor: &T, cx: &mut Context<T>) {
    let this = cx.entity().downgrade();
    let insert = move |reply: &SavedReply, window: &mut Window, cx: &mut App| {
        this.update(cx, |this, cx| insert_reply(this, reply, window, cx))
            .ok();
    };
    // What the user may want to keep: the selected part, or everything.
    let field = editor.text_field().read(cx);
    let text = match field.selected_text().trim() {
        "" => field.text().trim(),
        selected => selected,
    };
    let subject = editor.subject_field().map(|field| field.read(cx).text());
    let subject = subject.map(str::trim).filter(|subject| !subject.is_empty());
    let begun = SavedReply {
        language: Language::current().tag().to_owned(),
        subject: subject.map(str::to_owned),
        text: text.to_owned(),
        ..SavedReply::default()
    };
    let wanted = ReplyWanted {
        begun,
        then: Rc::new(insert),
    };
    let session = editor.tools().session.clone();
    session.update(cx, |session, cx| {
        session.put_question(Question::Reply(wanted), cx);
    });
}

fn insert_reply<T: Editor>(
    editor: &T,
    reply: &SavedReply,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    let filled = reply.filled(&editor.recipients(cx));
    if let Some(field) = editor.subject_field().cloned()
        && let Some(subject) = filled.subject
    {
        field.update(cx, |field, cx| {
            // A subject that somebody wrote stays.
            if field.text().trim().is_empty() {
                field.set_text(&subject, cx);
            }
        });
    }
    editor.text_field().clone().update(cx, |field, cx| {
        let start = field.selection().start;
        field.insert_text(&filled.text, window, cx);
        let blank = next_blank(&filled.text, 0).map(|blank| blank.range);
        if let Some(blank) = blank {
            field.select_part(start + blank.start..start + blank.end, window, cx);
        }
    });
    if reply.files.is_empty() {
        return;
    }
    let reply = reply.clone();
    let looking = cx.background_spawn(async move { (reply.missing_files(), reply.files) });
    let tools = editor.tools();
    let (tray, session) = (tools.files.downgrade(), tools.session.downgrade());
    cx.spawn(async move |_, cx| {
        let (missing, mut files) = looking.await;
        files.retain(|file| !missing.contains(file));
        tray.update(cx, |tray, cx| tray.add(&files, cx)).ok();
        if !missing.is_empty() {
            let names = missing.iter().map(|file| file.display().to_string());
            let names = names.collect::<Vec<_>>().join(", ");
            session
                .update(cx, |session, cx| {
                    session.tell(t!("replies.file_gone", file = names), cx);
                })
                .ok();
        }
    })
    .detach();
}

/// Selects the next place to fill in of the field that has the keyboard. False
/// when there is none, or when it is the only one and already selected.
pub fn to_next_blank<T: Editor>(editor: &T, window: &mut Window, cx: &mut Context<T>) -> bool {
    let fields = [Some(editor.text_field()), editor.subject_field()];
    let mut fields = fields.into_iter().flatten();
    let field = fields.find(|field| field.focus_handle(cx).is_focused(window));
    let Some(field) = field.cloned() else {
        return false;
    };
    field.update(cx, |field, cx| {
        let selected = field.selection();
        let next = next_blank(field.text(), selected.end);
        let next = next.filter(|blank| blank.range != selected);
        if let Some(blank) = &next {
            field.select_part(blank.range.clone(), window, cx);
        }
        next.is_some()
    })
}
