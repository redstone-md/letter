use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, Hsla,
    InspectorElementId, LayoutId, PaintQuad, Pixels, SharedString, Style, TextAlign, TextRun,
    TextStyle, UnderlineStyle, Window, WrappedLine, fill, point, px, relative, size,
};

use super::{
    field::{FieldLayout, TextField},
    formatting::{Look, looks},
};
use crate::shared::palette::Palette;

const CURSOR_WIDTH: Pixels = px(1.5);

/// Lays out and paints the text of a [`TextField`].
pub(super) struct TextFieldElement {
    field: Entity<TextField>,
}

pub(super) struct PreparedField {
    layout: FieldLayout,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl TextFieldElement {
    pub fn new(field: Entity<TextField>) -> Self {
        Self { field }
    }

    fn shape(
        field: &TextField,
        colors: (Hsla, Hsla, Hsla, Hsla),
        wrap_width: Option<Pixels>,
        style: &TextStyle,
        window: &Window,
    ) -> Vec<WrappedLine> {
        let (text_color, placeholder_color, link_color, blank_color) = colors;
        let displayed = field.displayed();
        let is_empty = displayed.is_empty();
        let (text, color): (SharedString, Hsla) = if is_empty {
            let hint = if field.shows_placeholder {
                field.placeholder.words()
            } else {
                SharedString::default()
            };
            (hint, placeholder_color)
        } else {
            (displayed, text_color)
        };
        let run = |len: usize, underlined: bool, look: Option<Look>| TextRun {
            len,
            font: match look {
                Some(Look::Bold) => style.font().bold(),
                Some(Look::Link(_) | Look::Blank) | None => style.font(),
            },
            color: match look {
                Some(Look::Link(color)) => color,
                Some(Look::Bold | Look::Blank) | None => color,
            },
            background_color: matches!(look, Some(Look::Blank)).then_some(blank_color),
            underline: underlined.then_some(UnderlineStyle {
                color: Some(color),
                thickness: px(1.),
                wavy: false,
            }),
            strikethrough: None,
        };
        let runs = match field.marked.as_ref().filter(|_| !is_empty) {
            Some(marked) => {
                let start = field.to_displayed(marked.start);
                let end = field.to_displayed(marked.end);
                vec![
                    run(start, false, None),
                    run(end - start, true, None),
                    run(text.len() - end, false, None),
                ]
            }
            None if field.formatted && !is_empty => looks(&text, link_color)
                .map(|(len, look)| run(len, matches!(look, Some(Look::Link(_))), look))
                .collect(),
            None => vec![run(text.len(), false, None)],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        window
            .text_system()
            .shape_text(
                text,
                font_size,
                &runs,
                wrap_width.filter(|_| field.multiline),
                None,
            )
            .map(|lines| lines.into_vec())
            .unwrap_or_default()
    }

    fn selection_quads(field: &TextField, layout: &FieldLayout, color: Hsla) -> Vec<PaintQuad> {
        let range = field.buffer.selection();
        if range.is_empty() {
            return Vec::new();
        }
        let start = TextField::position_of(layout, field.to_displayed(range.start));
        let end = TextField::position_of(layout, field.to_displayed(range.end));
        let mut quads = Vec::new();
        let mut top = start.y;
        while top <= end.y {
            let left = if top == start.y { start.x } else { px(0.) };
            let right = if top == end.y {
                end.x
            } else {
                layout.bounds.size.width
            };
            let origin = layout.bounds.origin + point(left, top);
            let area = Bounds::new(origin, size(right - left, layout.line_height));
            quads.push(fill(area, color));
            top += layout.line_height;
        }
        quads
    }
}

impl Element for TextFieldElement {
    type RequestLayoutState = ();
    type PrepaintState = PreparedField;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let line_height = window.line_height();
        if !self.field.read(cx).multiline {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        }
        let field = self.field.clone();
        let text_style = window.text_style();
        let layout = window.request_measured_layout(style, move |known, available, window, cx| {
            let width = known.width.or(match available.width {
                gpui::AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let color = text_style.color;
            let lines = Self::shape(
                field.read(cx),
                (color, color, color, color),
                width,
                &text_style,
                window,
            );
            let height = lines.iter().fold(px(0.), |height, line| {
                height + line.size(line_height).height
            });
            size(width.unwrap_or_default(), height.max(line_height))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PreparedField {
        let palette = Palette::of(cx);
        let field = self.field.read(cx);
        let line_height = window.line_height();
        let colors = (palette.text, palette.muted, palette.ink, palette.pen);
        let mut layout = FieldLayout {
            lines: Self::shape(
                field,
                colors,
                Some(bounds.size.width),
                &window.text_style(),
                window,
            ),
            bounds,
            line_height,
        };
        let cursor = if field.buffer.text().is_empty() {
            point(px(0.), px(0.))
        } else {
            TextField::position_of(&layout, field.to_displayed(field.buffer.cursor()))
        };
        // A long single line scrolls sideways to keep the cursor in view.
        let overflow = cursor.x + CURSOR_WIDTH - bounds.size.width;
        if !field.multiline && overflow > px(0.) {
            layout.bounds.origin.x -= overflow;
        }
        let selection = Self::selection_quads(field, &layout, palette.accent.opacity(0.35));
        let visible = field.focus.is_focused(window) && field.buffer.selection().is_empty();
        let cursor = visible.then(|| {
            let origin = layout.bounds.origin + cursor;
            fill(
                Bounds::new(origin, size(CURSOR_WIDTH, line_height)),
                palette.accent,
            )
        });
        PreparedField {
            layout,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepared: &mut PreparedField,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        let handler = ElementInputHandler::new(bounds, self.field.clone());
        window.handle_input(&focus, handler, cx);

        let mask = Some(gpui::ContentMask { bounds });
        window.with_content_mask(mask, |window| {
            let line_height = prepared.layout.line_height;
            let align = TextAlign::Left;
            let mut top = prepared.layout.bounds.origin;
            let lines = prepared.layout.lines.iter().map(|line| {
                let origin = top;
                top.y += line.size(line_height).height;
                (line, origin)
            });
            let lines: Vec<_> = lines.collect();
            let mut painted = Vec::new();
            for (line, origin) in &lines {
                painted.push(line.paint_background(*origin, line_height, align, None, window, cx));
            }
            // Over the colour of open places, or a chosen one looks like the rest.
            for quad in prepared.selection.drain(..) {
                window.paint_quad(quad);
            }
            for (line, origin) in &lines {
                painted.push(line.paint(*origin, line_height, align, None, window, cx));
            }
            for error in painted.into_iter().filter_map(Result::err) {
                tracing::warn!(%error, "cannot paint text");
            }
            if let Some(cursor) = prepared.cursor.take() {
                window.paint_quad(cursor);
            }
        });
        let layout = FieldLayout {
            lines: std::mem::take(&mut prepared.layout.lines),
            bounds: prepared.layout.bounds,
            line_height: prepared.layout.line_height,
        };
        self.field
            .update(cx, |field, _| field.layout = Some(layout));
    }
}
