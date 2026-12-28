//! What keys, menus and buttons ask the window to do.

use gpui::{Context, Div, Window, actions, div, prelude::*};
use letter_core::Place;
use letter_mail::FolderRole;
use letter_settings::MailMode;

use super::Workspace;
use crate::session::{Page, Session};

actions!(
    workspace,
    [
        Archive,
        Compose,
        Delete,
        Dismiss,
        FocusNext,
        FocusPrevious,
        Next,
        OpenCurrent,
        Previous,
        Search,
        ShowMail,
        ShowMessenger,
        ShowNow,
        ShowSettings,
        Synchronize,
        ToggleSidebar,
        Undo,
    ]
);

impl Workspace {
    /// The root element of the window, listening to every action.
    pub(super) fn actions(&self, cx: &mut Context<Self>) -> Div {
        div()
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(|this, _: &Compose, window, cx| {
                this.update(cx, |session, cx| session.show(Page::Compose, cx));
                this.composer
                    .update(cx, |composer, cx| composer.focus_first(window, cx));
            }))
            .on_action(cx.listener(|this, _: &ShowSettings, _, cx| {
                this.update(cx, |session, cx| session.show(Page::Settings, cx));
            }))
            .on_action(cx.listener(|this, _: &Synchronize, _, cx| {
                this.update(cx, Session::synchronize);
            }))
            .on_action(cx.listener(|this, _: &ShowNow, _, cx| {
                this.update(cx, |session, cx| session.open_place(Place::NeedsMe, cx));
            }))
            .on_action(cx.listener(|this, _: &ShowMail, _, cx| {
                this.update(cx, |session, cx| session.set_mode(MailMode::Mail, cx));
            }))
            .on_action(cx.listener(|this, _: &ShowMessenger, _, cx| {
                this.update(cx, |session, cx| session.set_mode(MailMode::Messenger, cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.update(cx, Session::toggle_sidebar);
            }))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.update(cx, Session::undo)))
            .on_action(cx.listener(Self::open_current))
            .on_action(cx.listener(|this, _: &Next, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &Previous, window, cx| this.step(false, window, cx)))
            .on_action(cx.listener(|this, _: &Archive, _, cx| {
                this.update(cx, |session, cx| {
                    session.move_current(FolderRole::Archive, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                this.update(cx, |session, cx| {
                    session.move_current(FolderRole::Trash, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &Search, window, cx| {
                this.update(cx, Session::show_home);
                this.list
                    .update(cx, |list, cx| list.focus_search(window, cx));
            }))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
    }

    /// Closes whatever is on top.
    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            if session.page == Page::Mail && session.is_wide() && session.mail.is_reading {
                session.close_reader(cx);
            } else if session.page == Page::Mail && !session.mail.query.is_empty() {
                session.search("", cx);
            } else {
                session.show_home(cx);
            }
        });
    }

    /// The list takes the keyboard back from the sidebar, or Enter would press
    /// the button there and not open the message.
    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.session.read(cx).page == Page::Mail {
            window.focus(&self.focus, cx);
        }
        self.update(cx, |session, cx| session.step(forward, cx));
    }

    /// Enter opens the highlighted message, unless something else has focus.
    fn open_current(&mut self, _: &OpenCurrent, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let has_list = session.page == Page::Mail && !session.is_messenger();
        match session.mail.cursor {
            Some(id) if has_list && self.focus.is_focused(window) => {
                self.update(cx, |session, cx| session.open_message(id, cx));
            }
            _ => cx.propagate(),
        }
    }
}
