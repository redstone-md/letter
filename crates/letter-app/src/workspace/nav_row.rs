use gpui::{
    AnimationExt, AnyElement, App, ClickEvent, ElementId, FontWeight, SharedString, Window, div,
    prelude::*, px,
};

use crate::shared::{
    motion::snappy,
    palette::Palette,
    ui::{Hover, IconName, compact_count, icon},
};

pub const ROW_HEIGHT: f32 = 32.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A line of the sidebar. Its icon stays visible when the sidebar is narrow.
#[derive(IntoElement)]
pub struct NavRow {
    id: ElementId,
    label: SharedString,
    mark: Option<AnyElement>,
    icon: Option<IconName>,
    count: u32,
    is_nested: bool,
    is_current: bool,
    is_hidden: bool,
    /// Whether the row's children are shown, and what toggles them.
    disclosure: Option<(bool, ClickHandler)>,
    on_click: Option<ClickHandler>,
}

impl NavRow {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            mark: None,
            icon: None,
            count: 0,
            is_nested: false,
            is_current: false,
            is_hidden: false,
            disclosure: None,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Drawn in place of an icon.
    pub fn mark(mut self, mark: impl IntoElement) -> Self {
        self.mark = Some(mark.into_any_element());
        self
    }

    pub fn count(mut self, count: u32) -> Self {
        self.count = count;
        self
    }

    pub fn nested(mut self) -> Self {
        self.is_nested = true;
        self
    }

    pub fn current(mut self, is_current: bool) -> Self {
        self.is_current = is_current;
        self
    }

    /// Keeps rows of a folded section out of reach of the Tab key.
    pub fn hidden(mut self, is_hidden: bool) -> Self {
        self.is_hidden = is_hidden;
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

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for NavRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let hover = Hover::new(&self.id, window, cx);
        let color = if self.is_current {
            palette.sidebar_text
        } else {
            palette.sidebar_muted
        };
        hover
            .track(div().id(self.id))
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .aria_selected(self.is_current)
            .relative()
            .h(px(ROW_HEIGHT))
            .w_full()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .pl(px(if self.is_nested { 14. } else { 10. }))
            .pr_2()
            .rounded(px(8.))
            .cursor_pointer()
            .overflow_hidden()
            .when(!self.is_hidden, |this| this.tab_index(0))
            .text_size(px(if self.is_nested { 13. } else { 13.5 }))
            .text_color(color)
            .when(self.is_current, |this| this.font_weight(FontWeight::MEDIUM))
            .active(|style| style.opacity(0.7))
            .focus_visible(|style| style.border_2().border_color(palette.sidebar_text))
            .child(hover.fill(palette.sidebar_text.opacity(0.07), px(8.)))
            .children(self.icon.map(|name| icon(name, px(16.), color)))
            .children(self.mark)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.label),
            )
            .when(self.count > 0, |this| {
                this.child(
                    div()
                        .relative()
                        .flex_none()
                        .text_size(px(12.))
                        .child(compact_count(self.count)),
                )
            })
            .children(self.disclosure.map(|(is_open, toggle)| {
                div()
                    .id("disclosure")
                    .relative()
                    .size(px(20.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        toggle(event, window, cx);
                    })
                    .child(icon(IconName::ChevronRight, px(14.), color).with_spring(
                        "chevron",
                        snappy(is_open),
                        |chevron, phase| {
                            let turn = phase.interpolate(0., std::f32::consts::FRAC_PI_2);
                            chevron.with_transformation(gpui::Transformation::rotate(
                                gpui::radians(turn),
                            ))
                        },
                    ))
            }))
            .when_some(self.on_click, |this, handler| this.on_click(handler))
    }
}
