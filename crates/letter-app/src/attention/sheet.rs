//! What is asked about an item at the moment: until when, which date, or why it
//! stands where it does.

use gpui::{
    AnyView, App, Context, Entity, FocusHandle, Focusable as _, KeyBinding, Window, prelude::*,
};

use super::{later_sheet::LaterSheet, why::WhySheet};
use crate::{
    session::{Session, attention_state::Asking},
    shared::{keys::main_key, motion::Presence},
};

/// Inside of it letters belong to the sheet and decide about nothing.
pub const CONTEXT: &str = "Sheet";

gpui::actions!(sheet, [Accept, ChooseNext, ChoosePrevious, Tick, TickBack]);

pub fn bind_keys(cx: &mut App) {
    let list = Some("Sheet && !TextField");
    cx.bind_keys([
        KeyBinding::new("enter", Accept, Some(CONTEXT)),
        KeyBinding::new("down", ChooseNext, Some(CONTEXT)),
        KeyBinding::new("up", ChoosePrevious, Some(CONTEXT)),
        KeyBinding::new("space", Tick, list),
        KeyBinding::new(main_key!("z"), TickBack, list),
    ]);
}

/// Shows one sheet at a time, above everything.
pub struct Sheets {
    session: Entity<Session>,
    asking: Option<Asking>,
    sheet: Option<AnyView>,
    /// The focus of the open sheet, and where it goes afterwards.
    focus: Option<FocusHandle>,
    home: FocusHandle,
    presence: Presence,
}

impl Sheets {
    /// `home` has the keyboard while no sheet is open.
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        Self {
            session,
            asking: None,
            sheet: None,
            focus: None,
            home,
            presence: Presence::default(),
        }
    }

    /// An open sheet keeps the focus.
    pub fn allows_focus(&self, window: &Window, cx: &App) -> bool {
        let focus = self.focus.as_ref();
        focus.is_none_or(|focus| focus.contains_focused(window, cx))
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asking = session.read(cx).attention.asking.clone();
        if asking == self.asking {
            return;
        }
        self.asking.clone_from(&asking);
        self.presence
            .set(asking.is_some(), |this: &mut Self| &mut this.presence, cx);
        if let Some(focus) = self.focus.take()
            && focus.contains_focused(window, cx)
        {
            // The next key belongs to the page, also while the sheet fades.
            window.focus(&self.home, cx);
        }
        let session = self.session.clone();
        // The last sheet stays while it fades.
        self.sheet = match asking {
            Some(Asking::Why(item)) => {
                let sheet = cx.new(|cx| WhySheet::new(session, item, cx));
                window.focus(&sheet.focus_handle(cx), cx);
                self.focus = Some(sheet.read(cx).focus.clone());
                Some(sheet.into())
            }
            Some(asking) => {
                let sheet = cx.new(|cx| LaterSheet::new(session, &asking, cx));
                window.focus(&sheet.focus_handle(cx), cx);
                self.focus = Some(sheet.read(cx).focus.clone());
                Some(sheet.into())
            }
            None => self.sheet.take(),
        };
        cx.notify();
    }
}

impl Render for Sheets {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = self.sheet.clone().filter(|_| self.presence.is_mounted());
        // Without a sheet it takes no room and hides nothing.
        gpui::div().when_some(sheet, |this, sheet| this.absolute().inset_0().child(sheet))
    }
}
