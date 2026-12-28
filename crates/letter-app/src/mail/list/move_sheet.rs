//! V: the folder to which mail goes.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, IntoElement, KeyBinding,
    SharedString, Window, div, prelude::*, px,
};
use letter_mail::{MailChange, MessageId};
use rust_i18n::t;

use super::{
    state::ListState,
    targets::{Target, targets},
};
use crate::{
    attention::{
        sheet::{Accept, ChooseNext, ChoosePrevious},
        sheet_frame::dialog,
    },
    session::Session,
    shared::{
        motion::Presence,
        palette::Palette,
        plural::plural,
        ui::{TextField, TextFieldEvent, TypeScale, dp, icon},
    },
    workspace::Dismiss,
};

/// So many folders are shown at once; a letter or two finds the others.
const SHOWN: usize = 10;

/// A sheet like the others, but its field always has the keyboard.
const KEY_CONTEXT: &str = "Sheet FolderSheet";

/// Arrows go through the folders, not through the one line of the field.
pub(super) fn bind(cx: &mut App) {
    let field = Some("FolderSheet > TextField");
    cx.bind_keys([
        KeyBinding::new("down", ChooseNext, field),
        KeyBinding::new("up", ChoosePrevious, field),
    ]);
}

pub struct MoveSheet {
    session: Entity<Session>,
    field: Entity<TextField>,
    focus: FocusHandle,
    home: FocusHandle,
    presence: Presence,
    ids: Arc<Vec<MessageId>>,
    targets: Vec<Target>,
    chosen: usize,
}

impl Session {
    /// Asks where the ticked mail goes, or the row under the cursor.
    pub(super) fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let mut ids = self.selected_messages();
        if ids.is_empty() || self.mail.is_reading {
            ids = Vec::from_iter(self.current_message());
        }
        if !ids.is_empty() {
            self.area_mut::<ListState>().moving = Some(ids.into());
            cx.notify();
        }
    }

    /// Closes the sheet. False when it was not open.
    pub fn stop_choosing_folder(&mut self, cx: &mut Context<Self>) -> bool {
        let is_open = self
            .area::<ListState>()
            .is_some_and(|state| state.moving.is_some());
        if is_open {
            self.area_mut::<ListState>().moving = None;
            cx.notify();
        }
        is_open
    }
}

impl MoveSheet {
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let field = cx.new(|cx| TextField::new(t!("bulk.find_folder"), cx));
        cx.subscribe(&field, |this, _, event, cx| {
            match event {
                TextFieldEvent::Changed => this.chosen = 0,
                TextFieldEvent::Submitted => this.accept(cx),
            }
            cx.notify();
        })
        .detach();
        Self {
            session,
            field,
            focus: cx.focus_handle(),
            home,
            presence: Presence::default(),
            ids: Arc::default(),
            targets: Vec::new(),
            chosen: 0,
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let moving = session.read(cx).area::<ListState>();
        let moving = moving.and_then(|state| state.moving.clone());
        if moving.is_some() == self.presence.is_open() {
            return;
        }
        self.presence
            .set(moving.is_some(), |this: &mut Self| &mut this.presence, cx);
        let is_focused = self.focus.contains_focused(window, cx);
        if let Some(ids) = moving {
            self.ids = ids;
            self.chosen = 0;
            self.field.update(cx, |field, cx| field.set_text("", cx));
            window.focus(&self.field.focus_handle(cx), cx);
            self.find_targets(cx);
            let focus = self.focus.clone();
            session.update(cx, |session, _| session.held_focus = Some(focus));
        } else {
            session.update(cx, |session, _| session.held_focus = None);
            if is_focused {
                window.focus(&self.home, cx);
            }
        }
        cx.notify();
    }

    fn find_targets(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        self.targets = targets(&session.mail.folders, &[], session.listed_role());
        let (store, ids) = (session.services.store.clone(), self.ids.clone());
        let reading = cx.background_spawn(async move { store.accounts_of(&ids) });
        cx.spawn(async move |this, cx| {
            let accounts = reading.await;
            this.update(cx, |this, cx| {
                match accounts {
                    Ok(accounts) => {
                        let session = this.session.read(cx);
                        let (folders, from) = (&session.mail.folders, session.listed_role());
                        this.targets = targets(folders, &accounts, from);
                    }
                    Err(error) => this.session.update(cx, |session, _| session.report(error)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The folders that the field leaves, those that begin with it first.
    fn found(&self, cx: &App) -> Vec<&Target> {
        let words = self.field.read(cx).text().trim().to_lowercase();
        let mut found: Vec<_> = self
            .targets
            .iter()
            .filter_map(|target| Some((target.name.to_lowercase().find(&words)?, target)))
            .collect();
        found.sort_by_key(|(place, _)| *place > 0 && !words.is_empty());
        found.into_iter().map(|(_, target)| target).collect()
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let last = self.found(cx).len().saturating_sub(1);
        self.chosen = if forward {
            (self.chosen + 1).min(last)
        } else {
            self.chosen.saturating_sub(1)
        };
        cx.notify();
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let target = self.found(cx).get(self.chosen).map(|it| (*it).clone());
        let Some(target) = target else { return };
        let ids = self.ids.clone();
        self.session.update(cx, |session, cx| {
            session.stop_choosing_folder(cx);
            let named = matches!(target.change, MailChange::MoveTo(_)).then_some(target.name);
            session.act_on_many(ids, target.change, named, cx);
        });
    }

    fn row(&self, index: usize, target: &Target, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let is_chosen = index == self.chosen;
        div()
            .id(("target", index))
            .role(gpui::Role::ListBoxOption)
            .aria_label(target.name.clone())
            .aria_selected(is_chosen)
            .h(dp(32.))
            .px(dp(10.))
            .flex()
            .items_center()
            .gap(dp(10.))
            .rounded(px(7.))
            .map(|this| {
                if is_chosen {
                    this.bg(palette.selected)
                } else {
                    this.hover(|style| style.bg(palette.hover))
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.chosen = index;
                this.accept(cx);
            }))
            .child(icon(target.icon, dp(16.), palette.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(target.name.clone()),
            )
            .into_any_element()
    }

    fn sheet(&self, title: &SharedString, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let found = self.found(cx);
        let first = self.chosen.saturating_sub(SHOWN - 1);
        let rows = found.iter().enumerate().skip(first).take(SHOWN);
        let rows: Vec<_> = rows
            .map(|(index, target)| self.row(index, target, cx))
            .collect();
        let hidden = found.len().saturating_sub(SHOWN);
        let nothing = found.is_empty().then(|| {
            div()
                .px(dp(10.))
                .py(dp(6.))
                .text_color(palette.muted)
                .child(t!("bulk.no_folder").into_owned())
        });
        div()
            .p(dp(20.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .type_body()
            .child(div().type_heading().child(title.clone()))
            .child(self.field.clone())
            .child(
                div()
                    .id("targets")
                    .role(gpui::Role::ListBox)
                    .min_h(dp(32. * 3.))
                    .flex()
                    .flex_col()
                    .children(rows)
                    .children(nothing),
            )
            .children((hidden > 0).then(|| {
                div()
                    .px(dp(10.))
                    .type_note()
                    .text_color(palette.muted)
                    .child(plural("bulk.more_folders", hidden as u64))
            }))
    }
}

impl Render for MoveSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.presence.is_mounted() {
            return div();
        }
        let count = plural("list.of_mail", self.ids.len() as u64);
        let title = SharedString::from(t!("bulk.where", count = count).into_owned());
        let sheet = self.sheet(&title, cx);
        let session = self.session.clone();
        let close = move |_: &mut Window, cx: &mut App| {
            session.update(cx, |session, cx| {
                session.stop_choosing_folder(cx);
            });
        };
        let is_open = self.presence.is_open();
        div()
            .absolute()
            .inset_0()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Accept, _, cx| this.accept(cx)))
            .on_action(cx.listener(|this, _: &ChooseNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &ChoosePrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| {
                this.session.update(cx, |session, cx| {
                    session.stop_choosing_folder(cx);
                });
            }))
            .child(dialog(
                (title.to_string(), sheet),
                is_open,
                &self.session,
                close,
                window,
                cx,
            ))
    }
}
