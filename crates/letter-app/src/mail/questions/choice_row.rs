use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::shared::{
    palette::Palette,
    ui::{IconName, TypeScale, dp, icon},
};

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One of several lines of which one is chosen.
#[derive(IntoElement)]
pub struct ChoiceRow {
    id: ElementId,
    label: SharedString,
    note: Option<SharedString>,
    is_chosen: bool,
    on_click: OnClick,
}

impl ChoiceRow {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        is_chosen: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            note: None,
            is_chosen,
            on_click: Box::new(on_click),
        }
    }

    /// Words at the other end of the line.
    pub fn note(mut self, note: Option<impl Into<SharedString>>) -> Self {
        self.note = note.map(Into::into);
        self
    }
}

impl RenderOnce for ChoiceRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let words = match &self.note {
            Some(note) => SharedString::from(format!("{}, {note}", self.label)),
            None => self.label.clone(),
        };
        let sign = self
            .is_chosen
            .then(|| icon(IconName::Check, dp(16.), palette.accent));
        div()
            .id(self.id)
            .role(gpui::Role::RadioButton)
            .aria_label(words)
            .aria_selected(self.is_chosen)
            .w_full()
            .h(dp(36.))
            .px(dp(12.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(10.))
            .rounded(px(7.))
            .type_body()
            .hover(|style| style.bg(palette.hover))
            .when(self.is_chosen, |row| {
                row.bg(palette.selected).font_weight(FontWeight::MEDIUM)
            })
            .on_click(self.on_click)
            .child(div().size(dp(16.)).flex_none().children(sign))
            .child(div().flex_none().max_w_full().truncate().child(self.label))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(palette.muted)
                    .children(self.note),
            )
    }
}
