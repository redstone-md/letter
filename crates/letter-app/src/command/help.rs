//! F1: the keys that work where the keyboard is.

use gpui::{
    Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, ScrollHandle, Window, div,
    prelude::*, px,
};
use rust_i18n::t;

use super::{
    Close,
    commands::{Group, all},
    field_view::TOP,
};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconButton, IconName, SmoothScroll, TypeScale, dp, float_shadow},
    },
};

const WIDTH: f32 = 720.;

/// A command and all keys that run it.
type NamedKeys = (String, Vec<String>);

pub struct Closed {
    /// The user wants to see every command.
    pub shows_all: bool,
}

pub struct Help {
    pub focus: FocusHandle,
    /// The name of a command and its key, by group.
    groups: Vec<(Group, Vec<NamedKeys>)>,
    is_in_field: bool,
    scroll: ScrollHandle,
    smooth: SmoothScroll,
}

impl EventEmitter<Closed> for Help {}

/// So many lines one column may be longer for the sake of a whole group.
const NEAR: usize = 2;

impl Help {
    /// `here` had the keyboard before.
    pub fn new(
        session: &Entity<Session>,
        here: &FocusHandle,
        is_in_field: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Self {
        let session = session.read(cx);
        let groups = Group::ALL.into_iter().map(|group| {
            let commands = all().filter(|command| command.group == group);
            let working = commands.filter(|command| (command.hindrance)(session).is_none());
            let keys = working.map(|command| (command.label(), command.keys_in(here, window)));
            let keys = keys.filter(|(_, keys)| !keys.is_empty());
            (group, keys.collect::<Vec<_>>())
        });
        let scroll = ScrollHandle::new();
        Self {
            focus: cx.focus_handle(),
            groups: groups.filter(|(_, keys)| !keys.is_empty()).collect(),
            is_in_field,
            smooth: SmoothScroll::new(&scroll),
            scroll,
        }
    }

    /// The heads and the keys below them, in two columns of about one height. A
    /// group may go on in the second one.
    fn columns(&self) -> [Vec<Line<'_>>; 2] {
        let mut left: Vec<_> = self
            .groups
            .iter()
            .flat_map(|(group, keys)| {
                let head = std::iter::once(Line::Head(*group));
                head.chain(keys.iter().map(Line::Keys))
            })
            .collect();
        let half = left.len().div_ceil(2);
        let is_head = |at: &usize| matches!(left.get(*at), Some(Line::Head(_)));
        // The next group begins the second column if it is near, so that no
        // key stands alone above it. A name stands above what it names.
        let near = half.saturating_sub(NEAR)..=half + NEAR;
        let near = near.filter(is_head).min_by_key(|at| at.abs_diff(half));
        let half = near.unwrap_or(half);
        let right = left.split_off(half);
        [left, right]
    }
}

/// A line of a column.
enum Line<'a> {
    Head(Group),
    Keys(&'a NamedKeys),
}

impl Line<'_> {
    fn draw(&self, is_first: bool, palette: Palette) -> Div {
        let (name, keys) = match self {
            Self::Head(group) => {
                return div()
                    .when(!is_first, |this| this.pt(dp(16.)))
                    .pb(dp(4.))
                    .type_note()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted)
                    .child(t!(group.key()).into_owned());
            }
            Self::Keys(line) => line,
        };
        let cap = |key: &String| {
            div()
                .min_w(dp(26.))
                .h(dp(22.))
                .px(dp(6.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .border_1()
                .border_color(palette.border_strong)
                .type_note()
                .font_weight(FontWeight::MEDIUM)
                .child(key.clone())
        };
        div()
            .h(dp(30.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .children(keys.iter().map(cap))
    }
}

impl Render for Help {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let room = window.viewport_size().height - dp(TOP + 24.).to_pixels(window.rem_size());
        let columns = self.columns().map(|lines| {
            let lines = lines.iter().enumerate();
            let lines = lines.map(|(index, line)| line.draw(index == 0, palette));
            div().flex_1().min_w_0().children(lines.collect::<Vec<_>>())
        });
        let head = div()
            .pl(dp(24.))
            .pr(dp(14.))
            .pt(dp(14.))
            .pb(dp(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(12.))
            .child(
                div()
                    .flex_1()
                    .type_heading()
                    .child(t!("command.keys_title").into_owned()),
            )
            .child(
                Button::new("all-commands", t!("command.keys_all"))
                    .small()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed { shows_all: true }))),
            )
            .child(
                IconButton::new("close-keys", IconName::Close, t!("command.close"))
                    .key("Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed { shows_all: false }))),
            );
        let columns = div()
            .id("keys")
            .max_h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(dp(24.))
            .pb(dp(24.))
            .flex()
            .items_start()
            .gap(dp(40.))
            .children(columns);
        div()
            .key_context("Sheet Keys")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(Closed { shows_all: false })))
            .id("help")
            .role(gpui::Role::Dialog)
            .aria_label(t!("command.keys_title").into_owned())
            .w(dp(WIDTH))
            .max_w_full()
            .max_h(room)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(12.))
            .bg(palette.surface)
            .shadow(float_shadow(palette))
            .type_body()
            .child(head)
            .children(self.is_in_field.then(|| {
                div()
                    .flex_none()
                    .px(dp(24.))
                    .pb(dp(10.))
                    .text_color(palette.muted)
                    .child(t!("command.keys_in_field").into_owned())
            }))
            .child(
                div()
                    .flex_initial()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(self.smooth.wrap_faded(columns, palette.surface)),
            )
    }
}
