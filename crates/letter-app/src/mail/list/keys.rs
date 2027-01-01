//! Keys that tick rows, act on them and go through a long list.

use gpui::{App, Context, Div, KeyBinding, actions, prelude::*};
use letter_mail::{FolderRole, MessageId};

use crate::{
    areas::bind_letters,
    session::{Page, Session},
    shared::keys::main_key,
    workspace::Workspace,
};

actions!(
    list,
    [
        ChooseFolder,
        GoToEnd,
        GoToStart,
        PageDown,
        PageUp,
        SelectAll,
        SelectNext,
        SelectPrevious,
        ToggleSeen,
        ToggleSelected,
    ]
);

/// Nothing is being written, and no sheet is open.
const LIST: &str = "Workspace && !TextField && !Sheet";

/// How far a key goes at once.
#[derive(Debug, Clone, Copy)]
enum Leap {
    Start,
    End,
    Screen { forward: bool },
}

pub(super) fn bind(cx: &mut App) {
    bind_letters(
        [
            ("x", Box::new(ToggleSelected)),
            ("m", Box::new(ToggleSeen)),
            ("v", Box::new(ChooseFolder)),
        ],
        cx,
    );
    let list = Some(LIST);
    cx.bind_keys([
        KeyBinding::new("shift-down", SelectNext, list),
        KeyBinding::new("shift-up", SelectPrevious, list),
        KeyBinding::new(main_key!("a"), SelectAll, list),
        KeyBinding::new("home", GoToStart, list),
        KeyBinding::new("end", GoToEnd, list),
        KeyBinding::new("pageup", PageUp, list),
        KeyBinding::new("pagedown", PageDown, list),
    ]);
}

pub(super) fn listen(root: Div, cx: &mut Context<Workspace>) -> Div {
    let root = Workspace::on::<ToggleSelected>(root, Session::toggle_current, cx);
    let root = Workspace::on::<ToggleSeen>(root, Session::toggle_seen, cx);
    let root = Workspace::on::<ChooseFolder>(root, Session::choose_folder, cx);
    let root = Workspace::on::<SelectAll>(root, Session::select_all, cx);
    let root = Workspace::on::<SelectNext>(root, |it, cx| it.select_step(true, cx), cx);
    let root = Workspace::on::<SelectPrevious>(root, |it, cx| it.select_step(false, cx), cx);
    root.on_action(leap::<GoToStart>(Leap::Start, cx))
        .on_action(leap::<GoToEnd>(Leap::End, cx))
        .on_action(leap::<PageUp>(Leap::Screen { forward: false }, cx))
        .on_action(leap::<PageDown>(Leap::Screen { forward: true }, cx))
}

/// Goes on to whatever else knows the key when no list is on the screen.
fn leap<A>(
    leap: Leap,
    cx: &Context<Workspace>,
) -> impl Fn(&A, &mut gpui::Window, &mut App) + 'static {
    cx.listener(move |this: &mut Workspace, _: &A, _, cx| {
        let session = this.session().clone();
        let has_gone = session.update(cx, |session, cx| session.leap(leap, cx));
        if !has_gone {
            cx.propagate();
        }
    })
}

impl Session {
    /// Opens a row: a draft where it goes on, anything else to be read.
    pub fn open_listed(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let row = self.mail.rows.message(id);
        let Some(row) = row.filter(|_| self.listed_role() == Some(FolderRole::Drafts)) else {
            return self.open_message(id, cx);
        };
        let account = row.account.clone();
        self.mail.cursor = Some(id);
        self.adopt_draft(&account, id, cx);
    }

    fn leap(&mut self, leap: Leap, cx: &mut Context<Self>) -> bool {
        // A mail beside the list is what the other keys mean. Pages go through
        // its text, and the ends of the list open like any other row.
        let is_beside = self.mail.is_reading;
        let has_list = self.page == Page::Mail
            && !self.is_messenger()
            && !self.is_list_covered()
            && !self.are_rows_gone()
            && !(is_beside && matches!(leap, Leap::Screen { .. }));
        let last = self.mail.rows.len().checked_sub(1);
        let (Some(last), true) = (last, has_list) else {
            return false;
        };
        let cursor = self.mail.cursor.and_then(|id| self.position(id));
        // One row stays in sight, so that nobody loses the place.
        let screen = self.mail.view.len().saturating_sub(2).max(1);
        let from = cursor.unwrap_or(self.mail.view.start);
        let to = match leap {
            Leap::Start => 0,
            Leap::End => last,
            Leap::Screen { forward: true } => (from + screen).min(last),
            Leap::Screen { forward: false } => from.saturating_sub(screen),
        };
        match self.mail.rows.id_at(to) {
            Some(id) if is_beside => self.open_message(id, cx),
            id => self.mail.cursor = id,
        }
        cx.notify();
        true
    }
}
