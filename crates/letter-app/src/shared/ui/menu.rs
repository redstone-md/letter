//! A list of actions that opens below a button.

use std::rc::Rc;

use gpui::{
    Anchor, App, Context, Entity, EventEmitter, FocusHandle, KeyBinding, SharedString, Window,
    actions, anchored, deferred, div, point, prelude::*, px,
};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp, float_shadow},
};
use crate::shared::palette::Palette;

/// "Sheet" keeps the letters of the page away: they decide about mail.
const CONTEXT: &str = "Menu Sheet";
const MENU: &str = "Menu";
/// In units of the text size, see `dp`.
const WIDTH: f32 = 232.;

actions!(menu, [ChooseNext, ChoosePrevious, Press, Close]);

/// The menu wants to go; its owner drops it.
pub struct MenuClosed;

type Act = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct MenuEntry {
    icon: IconName,
    label: SharedString,
    key: Option<SharedString>,
    act: Act,
}

impl MenuEntry {
    pub fn new(
        icon: IconName,
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            icon,
            label: label.into(),
            key: None,
            act: Rc::new(act),
        }
    }

    /// The shortcut that does the same.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }
}

pub struct Menu {
    entries: Vec<MenuEntry>,
    chosen: usize,
    focus: FocusHandle,
    /// Has the keyboard again afterwards.
    home: Option<FocusHandle>,
}

impl EventEmitter<MenuClosed> for Menu {}

impl Menu {
    pub fn bind_keys(cx: &mut App) {
        cx.bind_keys([
            KeyBinding::new("down", ChooseNext, Some(MENU)),
            KeyBinding::new("tab", ChooseNext, Some(MENU)),
            KeyBinding::new("up", ChoosePrevious, Some(MENU)),
            KeyBinding::new("shift-tab", ChoosePrevious, Some(MENU)),
            KeyBinding::new("enter", Press, Some(MENU)),
            KeyBinding::new("space", Press, Some(MENU)),
            KeyBinding::new("escape", Close, Some(MENU)),
        ]);
    }

    /// Takes the keyboard until it is closed.
    pub fn open(entries: Vec<MenuEntry>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let menu = Self {
            entries,
            chosen: 0,
            focus: cx.focus_handle(),
            home: window.focused(cx),
        };
        window.focus(&menu.focus, cx);
        cx.new(|_| menu)
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.entries.len().max(1);
        let by = if forward { 1 } else { count - 1 };
        self.chosen = (self.chosen + by) % count;
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(window)
            && let Some(home) = self.home.take()
        {
            window.focus(&home, cx);
        }
        cx.emit(MenuClosed);
    }

    fn press(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let act = self.entries.get(index).map(|entry| entry.act.clone());
        // The action may give the focus to something else.
        self.close(window, cx);
        if let Some(act) = act {
            act(window, cx);
        }
    }

    fn row(&self, index: usize, entry: &MenuEntry, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let is_chosen = index == self.chosen;
        div()
            .id(index)
            .role(gpui::Role::MenuItem)
            .aria_label(entry.label.clone())
            .when(is_chosen, |this| {
                this.aria_active_descendant().bg(palette.selected)
            })
            .h(dp(32.))
            .px(dp(8.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(6.))
            .on_hover(cx.listener(move |this, is_over: &bool, _, cx| {
                if *is_over && this.chosen != index {
                    this.chosen = index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, window, cx| this.press(index, window, cx)))
            .child(icon(entry.icon, dp(16.), palette.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(entry.label.clone()),
            )
            .children(entry.key.clone().map(|key| {
                div()
                    .flex_none()
                    .type_note()
                    .text_color(palette.muted)
                    .child(key)
            }))
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let entries = self.entries.iter().enumerate();
        let panel = div()
            .id("menu")
            .role(gpui::Role::Menu)
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &ChooseNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &ChoosePrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Press, window, cx| {
                this.press(this.chosen, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
            .occlude()
            .mt(dp(4.))
            .w(dp(WIDTH))
            .p(dp(4.))
            .flex()
            .flex_col()
            .rounded(px(10.))
            .border_1()
            .border_color(palette.border_strong)
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .text_color(palette.text)
            .children(entries.map(|(index, entry)| self.row(index, entry, cx)));
        // It takes the press, so that one on the button only closes the menu.
        let rest = div()
            .id("menu-rest")
            .size_full()
            .w(window.viewport_size().width)
            .h(window.viewport_size().height)
            .occlude()
            .on_any_mouse_down(cx.listener(|this, _, window, cx| this.close(window, cx)));
        div()
            .absolute()
            .top_full()
            .right_0()
            .child(deferred(
                anchored().position(point(px(0.), px(0.))).child(rest),
            ))
            .child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopRight)
                        .snap_to_window_with_margin(px(8.))
                        .child(panel),
                )
                .with_priority(1),
            )
    }
}
