//! Keys of the open mail that act wherever the keyboard is.

use gpui::{App, Context, Div, KeyBinding, Window, actions, prelude::*, px};
use letter_mail::MessageId;

use super::{Reader, link_walk::LINKS, newsletter};
use crate::{
    areas::Area,
    command::{Command, commands, on_open_mail},
    session::{Session, writing::ForwardAs},
    shared::{keys::main_key, ui::Menu},
    workspace::Workspace,
};

/// How much of the view a page is; the rest is seen twice, to find the place.
const PAGE: f32 = 0.88;
/// Somebody who writes means the draft, which is saved already.
const NOT_WRITING: &str = "Workspace && !TextField";
const READING: &str = "Workspace && !TextField && !Sheet";

actions!(
    reader,
    [SaveAs, PageDown, PageUp, ReplyToAll, Forward, ForwardFile]
);

pub struct ReaderArea;

impl Area for ReaderArea {
    fn bind_keys(&self, cx: &mut App) {
        Menu::bind_keys(cx);
        newsletter::bind_keys(cx);
        cx.bind_keys([
            KeyBinding::new(main_key!("s"), SaveAs, Some(NOT_WRITING)),
            KeyBinding::new("shift-r", ReplyToAll, Some(READING)),
            KeyBinding::new("f", Forward, Some(READING)),
            KeyBinding::new("space", PageDown, Some(READING)),
            KeyBinding::new("shift-space", PageUp, Some(READING)),
            KeyBinding::new("pagedown", PageDown, Some(READING)),
            KeyBinding::new("pageup", PageUp, Some(READING)),
        ]);
    }

    fn commands(&self) -> &'static [Command] {
        static OF_READER: [Command; 7] = commands! {
            Decide: "command.do.save", "save", Download, SaveAs, on_open_mail;
            Decide: "letter.reply_all", "reply", ReplyAll, ReplyToAll, on_open_mail;
            Decide: "newsletters.leave", "unsubscribe", Newspaper, newsletter::Unsubscribe, on_open_mail;
            Decide: "letter.forward", "forward", Forward, Forward, on_open_mail;
            Decide: "letter.forward_file", "forward", Forward, ForwardFile, on_open_mail;
            Lists: "command.do.page_down", "screen", ChevronDown, PageDown, on_open_mail;
            Lists: "command.do.page_up", "screen", ChevronUp, PageUp, on_open_mail;
        };
        &OF_READER
    }

    fn listen(&self, root: Div, cx: &mut Context<Workspace>) -> Div {
        let root = newsletter::listen(root, cx);
        let root = Workspace::on::<SaveAs>(root, Session::save_current, cx);
        root.on_action(cx.listener(|this, _: &PageDown, window, cx| {
            turn(this, true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &PageUp, window, cx| {
            turn(this, false, window, cx);
        }))
        .on_action(cx.listener(|this, _: &ReplyToAll, window, cx| {
            this.reader
                .update(cx, |reader, cx| reader.focus_reply_to_all(window, cx));
        }))
        .on_action(cx.listener(|this, _: &Forward, _, cx| {
            this.reader
                .update(cx, |reader, cx| reader.forward_current(ForwardAs::Text, cx));
        }))
        .on_action(cx.listener(|this, _: &ForwardFile, _, cx| {
            this.reader
                .update(cx, |reader, cx| reader.forward_current(ForwardAs::File, cx));
        }))
    }
}

fn turn(workspace: &Workspace, forward: bool, window: &Window, cx: &mut Context<Workspace>) {
    // Space presses the button that has the focus.
    let stack = window.context_stack();
    let is_on_text = stack.last().is_some_and(|context| context.contains(LINKS));
    let is_free = is_on_text || workspace.focus.is_focused(window);
    let reader = workspace.reader.clone();
    let has_turned = is_free && reader.update(cx, |reader, cx| reader.turn(forward, window, cx));
    if !has_turned {
        cx.propagate();
    }
}

impl Reader {
    pub(super) fn forward_current(&self, way: ForwardAs, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let id = session.mail.selected.filter(|_| session.mail.is_reading);
        if let Some(id) = id {
            self.forward(id, way, cx);
        }
    }

    /// The pictures on screen travel along; others would tell their sender.
    pub(super) fn forward(&self, id: MessageId, way: ForwardAs, cx: &mut Context<Self>) {
        let has_pictures = self.letters.loading.contains(&id);
        self.with_message(id, cx, |session, message, cx| {
            session.forward(message, way, has_pictures, cx);
        });
    }

    /// Gives the keyboard to the first link of the open mail, so that Tab does
    /// not go through the whole window before. False when there is none.
    pub fn enter_links(&self, window: &mut Window, cx: &mut App) -> bool {
        /// Buttons above and beside a text.
        const STOPS: usize = 100;
        if !self.session.read(cx).mail.is_reading {
            return false;
        }
        let before = window.focused(cx);
        window.focus(&self.beginning, cx);
        for _ in 0..STOPS {
            window.focus_next(cx);
            let stack = window.context_stack();
            let is_at = |context| stack.last().is_some_and(|it| it.contains(context));
            if is_at(LINKS) {
                return true;
            }
            // The answer stands below the text.
            if is_at("TextField") {
                break;
            }
        }
        if let Some(before) = before {
            window.focus(&before, cx);
        }
        false
    }

    /// False while no mail is open.
    fn turn(&self, forward: bool, window: &Window, cx: &mut Context<Self>) -> bool {
        let session = self.session.read(cx);
        if !session.page.is_ground() || !session.mail.is_reading {
            return false;
        }
        if self.arriving.is_some() {
            // The text that could be turned is not there yet.
            return true;
        }
        let height = self.scroll.bounds().size.height * PAGE;
        let distance = if forward { height } else { -height };
        if height > px(0.) {
            self.smooth.glide_by(distance, cx.entity_id(), window, cx);
        }
        true
    }
}
