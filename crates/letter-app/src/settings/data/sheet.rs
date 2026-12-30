//! One sheet above the settings: what an import would change, or what going
//! back to a copy takes away.

use std::{
    mem::{Discriminant, discriminant},
    sync::Arc,
};

use gpui::{
    App, Context, Div, Entity, FocusHandle, ListAlignment, ListState, Window, div, prelude::*, px,
};
use letter_work::ImportPreview;

use super::preview::{Line, lines};
use crate::{
    attention::{
        sheet::{Accept, ChooseNext, ChoosePrevious},
        sheet_frame::dialog_of,
    },
    session::{
        Session,
        data::{Asking, BackStage, DataState, ImportStage, Importing},
    },
    shared::{
        motion::Presence,
        palette::Palette,
        ui::{Button, SmoothScroll, TypeScale, dp},
    },
    workspace::Dismiss,
};

const WIDTH: f32 = 640.;
const KEY_CONTEXT: &str = "Sheet DataSheet";
/// One press of an arrow.
const STEP: f32 = 80.;

/// Buttons come and go with it.
#[derive(PartialEq)]
enum Step {
    Import(Discriminant<ImportStage>),
    GoBack(Discriminant<BackStage>),
}

impl Step {
    fn of(asking: &Asking) -> Self {
        match asking {
            Asking::Import(import) => Self::Import(discriminant(&import.stage)),
            Asking::GoBack(asked) => Self::GoBack(discriminant(&asked.stage)),
        }
    }
}

pub struct DataSheet {
    pub(super) session: Entity<Session>,
    focus: FocusHandle,
    home: FocusHandle,
    presence: Presence,
    step: Option<Step>,
    /// What `lines` was made of.
    shown: Option<Arc<ImportPreview>>,
    pub(super) lines: Vec<Line>,
    pub(super) list: ListState,
    pub(super) smooth: SmoothScroll,
}

/// Title, middle and buttons of what is asked.
pub(super) struct Parts {
    pub title: String,
    pub aside: Option<String>,
    pub body: Div,
    pub foot: Div,
}

impl DataSheet {
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let list = ListState::new(0, ListAlignment::Top, px(200.));
        Self {
            session,
            focus: cx.focus_handle(),
            home,
            presence: Presence::default(),
            step: None,
            shown: None,
            lines: Vec::new(),
            smooth: SmoothScroll::list(&list),
            list,
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = session.read(cx).area::<DataState>();
        let is_open = state.is_some_and(|state| state.is_open);
        let asking = state.and_then(|state| state.asking.as_ref());
        let step = asking.map(Step::of);
        if !is_open && !self.presence.is_open() {
            return;
        }
        if let Some(Asking::Import(Importing {
            stage: ImportStage::Asking(_, preview),
            ..
        })) = asking
            && !self
                .shown
                .as_ref()
                .is_some_and(|it| Arc::ptr_eq(it, preview))
        {
            self.lines = lines(preview);
            self.shown = Some(preview.clone());
            self.list.reset(self.lines.len());
        }
        if is_open != self.presence.is_open() {
            self.presence
                .set(is_open, |this: &mut Self| &mut this.presence, cx);
            let held = is_open.then(|| self.focus.clone());
            session.update(cx, |session, _| session.held_focus = held);
            if !is_open {
                self.shown = None;
                if self.focus.contains_focused(window, cx) {
                    window.focus(&self.home, cx);
                }
            }
        }
        if is_open && self.step != step {
            // The button that was pressed is gone, and the keys with it.
            window.focus(&self.focus, cx);
        }
        self.step = step.filter(|_| is_open);
        cx.notify();
    }

    pub(super) fn close(&self, cx: &mut Context<Self>) {
        self.session.update(cx, Session::close_data_sheet);
    }

    /// Enter means the button on the right.
    pub(super) fn accept(&self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            let state = session.area::<DataState>();
            let state = state.filter(|state| state.is_open);
            match state.and_then(|state| state.asking.as_ref()) {
                Some(Asking::Import(import)) => match &import.stage {
                    ImportStage::Asking(..) => session.apply_import(cx),
                    ImportStage::Done(accounts) if !accounts.is_empty() => {
                        session.sign_in_to_imported(cx);
                    }
                    ImportStage::Reading | ImportStage::Applying => {}
                    ImportStage::Done(_) | ImportStage::Failed(_) => session.close_data_sheet(cx),
                },
                Some(Asking::GoBack(_)) => session.go_back_to_copy(cx),
                None => {}
            }
        });
    }

    pub(super) fn cancel(&self, label: String, cx: &Context<Self>) -> Button {
        Button::new("data-cancel", label)
            .key("Esc")
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
    }

    /// The button that Enter means too.
    pub(super) fn answer(&self, label: String, cx: &Context<Self>) -> Button {
        Button::new("data-accept", label)
            .primary()
            .key("Enter")
            .on_click(cx.listener(|this, _, _, cx| this.accept(cx)))
    }

    fn content(&self, parts: Parts, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        div()
            .flex()
            .flex_col()
            .type_body()
            .child(
                div()
                    .min_h(dp(56.))
                    .px(dp(24.))
                    .py(dp(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(dp(16.))
                    .child(div().flex_1().min_w_0().type_heading().child(parts.title))
                    .children(parts.aside.map(|aside| {
                        div()
                            .flex_none()
                            .type_note()
                            .text_color(palette.muted)
                            .child(aside)
                    })),
            )
            .child(parts.body.border_y_1().border_color(palette.border))
            .child(
                parts
                    .foot
                    .min_h(dp(56.))
                    .px(dp(24.))
                    .py(dp(12.))
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .items_center()
                    .justify_end()
                    .gap(dp(8.)),
            )
    }
}

impl Render for DataSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.presence.is_mounted() {
            return div();
        }
        let room = window.viewport_size().height / window.rem_size() * 16.;
        let asking = self.session.read(cx).area::<DataState>();
        let parts = match asking.and_then(|state| state.asking.as_ref()) {
            Some(Asking::Import(import)) => self.import(import, room, cx),
            Some(Asking::GoBack(asked)) => self.going_back(asked, cx),
            // It is gone while the sheet still leaves.
            None => return div(),
        };
        let title = parts.title.clone();
        let sheet = self.content(parts, cx);
        let session = self.session.clone();
        let close =
            move |_: &mut Window, cx: &mut App| session.update(cx, Session::close_data_sheet);
        let glide = |distance: f32| {
            cx.listener(
                move |this: &mut Self, _: &ChooseNext, window: &mut Window, cx| {
                    this.smooth
                        .glide_by(px(distance), cx.entity_id(), window, cx);
                },
            )
        };
        div()
            .absolute()
            .inset_0()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Accept, window, cx| {
                // On a button or a tick the key belongs to that.
                if this.focus.is_focused(window) {
                    this.accept(cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(glide(STEP))
            .on_action(cx.listener(|this, _: &ChoosePrevious, window, cx| {
                this.smooth.glide_by(px(-STEP), cx.entity_id(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.close(cx)))
            .child(dialog_of(
                WIDTH,
                (title, sheet),
                self.presence.is_open(),
                &self.session,
                close,
                window,
                cx,
            ))
    }
}
