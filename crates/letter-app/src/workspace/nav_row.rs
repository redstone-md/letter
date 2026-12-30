use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, SharedString, Window, div, prelude::*,
    px,
};

use crate::shared::{
    palette::Palette,
    phrase::colon,
    plural::grouped,
    ui::{IconName, Tooltip, TypeScale, dp, icon, inner_ring},
};

/// The size of the stamp of an account here.
pub const STAMP: f32 = 20.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Which kind of line of the sidebar it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    View,
    Account,
    Folder,
}

impl RowKind {
    pub fn height(self) -> f32 {
        match self {
            Self::View => 32.,
            Self::Account => 28.,
            Self::Folder => 26.,
        }
    }
}

/// What stands at the end of a line. Unread mail is never counted there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trailing {
    Nothing,
    /// Cases that wait for the user, on yellow.
    Waiting(u64),
    Count(u64),
    /// What is wrong with a mailbox.
    Lost(SharedString),
}

/// A line of the sidebar. In the rail only its symbol is left, and the label
/// moves into the tooltip.
#[derive(IntoElement)]
pub struct NavRow {
    id: ElementId,
    kind: RowKind,
    label: SharedString,
    /// The whole name where the label is a short one.
    full: Option<SharedString>,
    symbol: Symbol,
    trailing: Trailing,
    key: Option<SharedString>,
    is_current: bool,
    is_rail: bool,
    /// Whether the folders below are shown, and what toggles them.
    disclosure: Option<(bool, ClickHandler)>,
    on_click: ClickHandler,
}

enum Symbol {
    Icon(IconName),
    Mark(AnyElement),
}

impl NavRow {
    pub fn new(
        id: impl Into<ElementId>,
        kind: RowKind,
        symbol: IconName,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            full: None,
            symbol: Symbol::Icon(symbol),
            trailing: Trailing::Nothing,
            key: None,
            is_current: false,
            is_rail: false,
            disclosure: None,
            on_click: Box::new(on_click),
        }
    }

    /// Drawn in place of the icon.
    pub fn mark(mut self, mark: impl IntoElement) -> Self {
        self.symbol = Symbol::Mark(mark.into_any_element());
        self
    }

    /// What the label is short for: the tooltip, and what is read aloud.
    pub fn full(mut self, name: impl Into<SharedString>) -> Self {
        self.full = Some(name.into());
        self
    }

    pub fn trailing(mut self, trailing: Trailing) -> Self {
        self.trailing = trailing;
        self
    }

    /// The key that does the same, shown in the tooltip of the rail.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn current(mut self, is_current: bool) -> Self {
        self.is_current = is_current;
        self
    }

    pub fn rail(mut self, is_rail: bool) -> Self {
        self.is_rail = is_rail;
        self
    }

    pub fn disclosure(
        mut self,
        is_open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.disclosure = Some((is_open, Box::new(toggle)));
        self
    }
}

impl RenderOnce for NavRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (kind, is_rail) = (self.kind, self.is_rail);
        let color = if self.is_current {
            palette.desk_text
        } else if kind == RowKind::Account && !matches!(self.trailing, Trailing::Lost(_)) {
            palette.desk_text.opacity(0.85)
        } else {
            palette.desk_muted
        };
        // The rail has no room for what stands at the end of the line.
        let name = self.full.clone().unwrap_or_else(|| self.label.clone());
        let spoken: SharedString = match &self.trailing {
            Trailing::Nothing => name.clone(),
            Trailing::Waiting(count) | Trailing::Count(count) => {
                colon(&name, grouped(*count)).into()
            }
            Trailing::Lost(text) => colon(&name, text).into(),
        };
        let indent = match kind {
            RowKind::View => 10.,
            // Room for the arrow, also where there is none: the stamps stay in
            // their column on every page.
            RowKind::Account => 26.,
            RowKind::Folder => 48.,
        };
        let is_foldable = self.disclosure.is_some();
        let disclosure = self
            .disclosure
            .filter(|_| !is_rail)
            .map(|(is_open, toggle)| {
                let chevron = if is_open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                };
                div()
                    .id("disclosure")
                    .w(dp(20.))
                    .h_full()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        toggle(event, window, cx);
                    })
                    .child(icon(chevron, dp(12.), palette.desk_muted))
            });
        let symbol = match self.symbol {
            // As wide as the stamps below it, so that the names stand in line.
            Symbol::Icon(name) if kind == RowKind::Account => div()
                .w(dp(STAMP))
                .flex()
                .flex_none()
                .justify_center()
                .child(icon(name, dp(16.), color))
                .into_any_element(),
            Symbol::Icon(name) => icon(name, dp(16.), color).into_any_element(),
            Symbol::Mark(mark) => mark,
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(spoken.clone())
            .aria_selected(self.is_current)
            .relative()
            .h(dp(kind.height()))
            .w_full()
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(if kind == RowKind::View { 7. } else { 6. }))
            .type_body()
            .text_color(color)
            // The mark of the views glides, so it is drawn behind them.
            // The view has the strong one: two alike would ask which counts.
            .when(self.is_current && kind != RowKind::View, |this| {
                this.bg(palette.desk_selected.opacity(0.45))
            })
            .when(self.is_current, |this| this.font_weight(FontWeight::MEDIUM))
            .when(!self.is_current, |this| {
                this.hover(|style| style.bg(palette.desk_hover))
            })
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .on_click(self.on_click)
            .map(|this| {
                if is_rail {
                    let badge = match self.trailing {
                        Trailing::Waiting(count) => Some(
                            waiting_badge(count, palette)
                                .absolute()
                                .top(dp(-1.))
                                // Beside the icon and not over it.
                                .right(dp(-6.))
                                .min_w(dp(16.))
                                .h(dp(16.))
                                .px(dp(3.))
                                .type_note(),
                        ),
                        _ => None,
                    };
                    return this
                        .justify_center()
                        .tooltip(Tooltip::of(spoken, self.key))
                        .child(symbol)
                        .children(badge);
                }
                this.when_some(self.full, |this, full| {
                    this.tooltip(Tooltip::of(full, None))
                })
                .when(!is_foldable, |this| this.pl(dp(indent)))
                .pr(dp(6.))
                .gap(dp(if kind == RowKind::View { 10. } else { 6. }))
                .children(disclosure)
                .child(symbol)
                .child(div().flex_1().min_w_0().truncate().child(self.label))
                .children(trailing(self.trailing, palette))
            })
    }
}

/// How many cases wait, as a yellow stamp.
fn waiting_badge(count: u64, palette: Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .bg(palette.sun)
        .text_color(palette.on_sun)
        .font_weight(FontWeight::SEMIBOLD)
        .child(grouped(count))
}

fn trailing(content: Trailing, palette: Palette) -> Option<AnyElement> {
    let plain = div().flex_none().pr(dp(4.)).font_weight(FontWeight::NORMAL);
    Some(
        match content {
            Trailing::Nothing => return None,
            Trailing::Waiting(count) => waiting_badge(count, palette)
                .min_w(dp(22.))
                .h(dp(20.))
                .px(dp(6.)),
            Trailing::Count(count) => plain.child(grouped(count)),
            Trailing::Lost(text) => plain
                .type_note()
                .text_color(palette.desk_signal)
                .child(text),
        }
        .into_any_element(),
    )
}
