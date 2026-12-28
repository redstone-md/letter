//! What keys, menus and buttons ask the window to do.

mod attending;

use gpui::{Action, App, Context, Div, Window, actions, div, prelude::*};
use letter_core::Place;
use letter_mail::{FolderRole, MailChange, MailScope};
use letter_settings::MailMode;

use super::Workspace;
use crate::{
    areas,
    session::{Page, Session},
};

actions!(
    workspace,
    [
        Archive,
        CancelGo,
        Compose,
        Delete,
        Dismiss,
        Done,
        FocusNext,
        FocusPrevious,
        GoToTop,
        JudgeSpam,
        Later,
        NeedsMe,
        Next,
        /// After G, where a letter would otherwise decide something.
        NoAction,
        OpenCurrent,
        OpenFound,
        OpenPanel,
        PageDown,
        PageUp,
        Previous,
        Reply,
        Search,
        ShowAccounts,
        ShowLater,
        ShowMail,
        ShowMessenger,
        ShowNow,
        ShowSettings,
        ShowUnclear,
        StayVisible,
        Synchronize,
        ToggleSidebar,
        ToggleStar,
        Undo,
        Why,
    ]
);

type Change = fn(&mut Session, &mut Context<Session>);

impl Workspace {
    /// The root element of the window, listening to every action.
    pub(super) fn actions(&self, cx: &mut Context<Self>) -> Div {
        let root = div()
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::reply))
            .on_action(cx.listener(Self::open_current))
            .on_action(cx.listener(|this, _: &OpenFound, window, cx| {
                window.focus(&this.focus, cx);
                this.update(cx, Session::open_first_found);
            }))
            .on_action(cx.listener(|this, _: &Compose, window, cx| {
                this.update(cx, |session, cx| session.compose(cx));
                this.composer
                    .update(cx, |composer, cx| composer.focus_first(window, cx));
            }))
            .on_action(cx.listener(|this, _: &Next, window, cx| this.step(true, window, cx)))
            .on_action(cx.listener(|this, _: &Previous, window, cx| this.step(false, window, cx)))
            .on_action(cx.listener(|this, _: &PageDown, window, cx| this.turn(true, window, cx)))
            .on_action(cx.listener(|this, _: &PageUp, window, cx| this.turn(false, window, cx)))
            .on_action(cx.listener(|this, _: &Search, window, cx| {
                // The field stands above the list while the sidebar is a rail.
                this.update(cx, |session, cx| {
                    if session.page != Page::Mail {
                        session.prepare_search(cx);
                    }
                });
                this.list
                    .update(cx, |list, cx| list.focus_search(window, cx));
            }))
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                let is_free = this.focus.is_focused(window);
                let reader = this.reader.clone();
                if is_free && reader.update(cx, |reader, cx| reader.enter_links(window, cx)) {
                    return;
                }
                this.move_focus(Window::focus_next, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                this.move_focus(Window::focus_prev, window, cx);
            }))
            .on_action(|_: &NoAction, _, _| {})
            .on_action(|_: &CancelGo, _, _| {});
        let root = Self::pages(root, cx);
        let root = Self::decisions(root, cx);
        let root = Self::on::<Synchronize>(root, Session::synchronize, cx);
        let root = Self::on::<ToggleSidebar>(root, Session::toggle_sidebar, cx);
        let root = Self::on::<Undo>(root, Session::undo, cx);
        let root = Self::on::<Archive>(
            root,
            |session, cx| {
                if !session.act_on_selection(MailChange::Move(FolderRole::Archive), cx) {
                    session.move_current(FolderRole::Archive, cx);
                }
            },
            cx,
        );
        let root = Self::on::<Delete>(root, Session::delete_current, cx);
        areas::ALL
            .iter()
            .fold(root, |root, area| area.listen(root, cx))
    }

    /// An action that only the session has to do with.
    pub(crate) fn on<A: Action>(root: Div, change: Change, cx: &Context<Self>) -> Div {
        root.on_action(cx.listener(move |this, _: &A, _, cx| this.update(cx, change)))
    }

    fn pages(root: Div, cx: &Context<Self>) -> Div {
        let root = Self::on::<ShowNow>(root, |it, cx| it.go_to(Page::Now, cx), cx);
        let root = Self::on::<ShowUnclear>(root, |it, cx| it.go_to(Page::Unclear, cx), cx);
        let root = Self::on::<ShowLater>(root, |it, cx| it.go_to(Page::Later, cx), cx);
        let root = Self::on::<ShowAccounts>(root, |it, cx| it.show(Page::Accounts, cx), cx);
        let root = Self::on::<ShowSettings>(root, |it, cx| it.show(Page::Settings, cx), cx);
        let root = Self::on::<ShowMail>(root, |it, cx| it.set_mode(MailMode::Mail, cx), cx);
        Self::on::<ShowMessenger>(
            root,
            |session, cx| session.set_mode(MailMode::Messenger, cx),
            cx,
        )
    }

    /// While a sheet is open the focus goes round inside of it.
    fn move_focus(
        &mut self,
        step: fn(&mut Window, &mut App),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        const STOPS: usize = 500;
        for _ in 0..STOPS {
            step(window, cx);
            let held = self.session.read(cx).held_focus.as_ref();
            let is_held = held.is_none_or(|focus| focus.contains_focused(window, cx));
            if is_held && self.sheets.read(cx).allows_focus(window, cx) {
                return;
            }
        }
    }

    /// Goes one step back: closes whatever is on top.
    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.update(cx, |session, cx| {
            if session.presence.is_closing {
                return session.stay_open(cx);
            }
            session.dismiss_notice(cx);
            let is_at_place = matches!(session.mail.scope, MailScope::Place { place, .. }
                if place != Place::Ordinary);
            if session.attention.asking.is_some() {
                session.stop_asking(cx);
            } else if session.page.is_ground() && session.is_wide() && session.mail.is_reading {
                session.close_reader(cx);
            } else if session.clear_selection(cx) {
            } else if session.page == Page::Mail && !session.mail.query.is_empty() {
                session.search("", cx);
            } else if matches!(session.page, Page::Unclear | Page::Later | Page::Area(_))
                || session.page == Page::Mail && session.is_at_place() && is_at_place
            {
                session.show(Page::Now, cx);
            } else {
                session.show_home(cx);
            }
        });
    }

    /// The list takes the keyboard back from the sidebar, or Enter would press
    /// the button there and not open the message.
    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.attention.asking.is_some() {
            return;
        }
        if session.page.is_ground() {
            window.focus(&self.focus, cx);
        }
        self.update(cx, |session, cx| session.step(forward, cx));
    }

    /// Enter opens the highlighted message, unless something else has focus.
    fn open_current(&mut self, _: &OpenCurrent, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if !self.focus.is_focused(window) {
            return cx.propagate();
        }
        if session.question().is_some() {
            return self.update(cx, |session, cx| {
                session.answer_question(cx);
            });
        }
        if session.page.is_attention() && !session.mail.is_reading {
            if let Some(item) = session.attention.cursor.clone() {
                self.update(cx, |session, cx| session.open_item(item, cx));
            }
            return;
        }
        if let Some(area) = areas::of(session.page).filter(|_| !session.mail.is_reading) {
            return self.update(cx, |session, cx| area.open_current(session, cx));
        }
        let has_list = session.page == Page::Mail && !session.is_messenger();
        match session.mail.cursor {
            Some(id) if has_list => {
                self.update(cx, |session, cx| session.open_listed(id, cx));
            }
            _ => cx.propagate(),
        }
    }
}
