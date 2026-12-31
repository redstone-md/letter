//! Everything else that can be done with one message.

use gpui::{Context, Div, Entity, Window, div, prelude::*};
use letter_mail::{Message, MessageId};
use rust_i18n::t;

use super::{Reader, reader_area::SaveAs};
use crate::{
    session::{Session, writing::ForwardAs},
    shared::{
        keys::shortcut,
        ui::{IconButton, IconName, Menu, MenuClosed, MenuEntry},
    },
};

/// The open menu of a message.
pub struct MessageMenu {
    of: MessageId,
    menu: Entity<Menu>,
}

type Act = fn(&mut Session, &Message, &mut Context<Session>);

impl Reader {
    pub(super) fn menu_button(&self, index: usize, message: &Message, cx: &Context<Self>) -> Div {
        let open = self.menu.as_ref().filter(|open| open.of == message.id);
        let button = IconButton::new(("more", index), IconName::More, t!("letter.more"));
        let message = message.clone();
        let button =
            button
                .active(open.is_some())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_menu(&message, window, cx);
                }));
        div()
            .relative()
            .child(button)
            .when_some(open, |this, open| {
                this.child(open.menu.clone())
                    .on_action(cx.listener(Self::save_from_menu))
            })
    }

    /// The key means the message whose menu is open, also an earlier one.
    fn save_from_menu(&mut self, _: &SaveAs, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.menu {
            let (id, menu) = (open.of, open.menu.clone());
            menu.update(cx, |menu, cx| menu.close(window, cx));
            self.with_message(id, cx, Session::save_original);
        }
    }

    fn open_menu(&mut self, message: &Message, window: &mut Window, cx: &mut Context<Self>) {
        let menu = Menu::open(self.menu_entries(message, cx), window, cx);
        cx.subscribe(&menu, |this, _, _: &MenuClosed, cx| {
            this.menu = None;
            cx.notify();
        })
        .detach();
        self.menu = Some(MessageMenu {
            of: message.id,
            menu,
        });
        cx.notify();
    }

    fn menu_entries(&self, message: &Message, cx: &Context<Self>) -> Vec<MenuEntry> {
        let entry = |icon, label: &str, act: Act| {
            let (reader, id) = (cx.entity().downgrade(), message.id);
            MenuEntry::new(icon, t!(label).into_owned(), move |_, cx| {
                reader
                    .update(cx, |this, cx| this.with_message(id, cx, act))
                    .ok();
            })
        };
        let files = message.attachments.iter();
        let has_files = files.filter(|file| !file.is_signature()).count() > 0;
        let save = entry(IconName::Download, "letter.save_as", Session::save_original);
        // The key saves the mail that was opened, not an earlier one.
        let is_current = self.session.read(cx).mail.selected == Some(message.id);
        let with_key = |entry: MenuEntry, key: &str| {
            if is_current {
                entry.key(key.to_owned())
            } else {
                entry
            }
        };
        let save = with_key(save, &shortcut("S"));
        let seen = if message.state.seen {
            "letter.mark_unseen"
        } else {
            "letter.mark_seen"
        };
        let seen = entry(IconName::MailOpen, seen, |session, message, cx| {
            session.toggle_seen_of(message.id, cx);
        });
        let place = entry(
            IconName::FolderInput,
            "letter.move_to",
            |session, message, cx| session.choose_folder_for(vec![message.id], cx),
        );
        let files = has_files.then(|| {
            entry(
                IconName::Paperclip,
                "letter.save_files",
                Session::save_all_attachments,
            )
        });
        let original = entry(
            IconName::FileText,
            "letter.show_original",
            Session::show_original,
        );
        let seen = with_key(seen, "M");
        let place = with_key(place, "V");
        let forward = |icon, label: &str, way: ForwardAs| {
            let (reader, id) = (cx.entity().downgrade(), message.id);
            MenuEntry::new(icon, t!(label).into_owned(), move |_, cx| {
                reader.update(cx, |this, cx| this.forward(id, way, cx)).ok();
            })
        };
        // What the user wrote once may serve again.
        let accounts = &self.session.read(cx).accounts;
        let mut identities = accounts.iter();
        let is_own = identities.any(|it| it.identity_of(&message.from.email).is_some());
        let keep = is_own.then(|| {
            let label = "replies.keep_mail";
            entry(IconName::Bookmark, label, Session::keep_as_reply)
        });
        let pass_on = forward(IconName::Forward, "letter.forward", ForwardAs::Text);
        let as_file = forward(IconName::Paperclip, "letter.forward_file", ForwardAs::File);
        let translate = |session: &mut Session, message: &Message, cx: &mut Context<Session>| {
            session.toggle_translation(message.id, cx);
        };
        let label = if self.is_translated(message.id, cx) {
            "translation.show_original"
        } else {
            "translation.button"
        };
        let translate = entry(IconName::Languages, label, translate);
        let entries = [
            Some(with_key(pass_on, "F")),
            Some(as_file),
            Some(with_key(translate, "T")),
            Some(seen),
            Some(place),
            Some(save),
            files,
            keep,
            Some(original),
        ];
        entries.into_iter().flatten().collect()
    }
}
