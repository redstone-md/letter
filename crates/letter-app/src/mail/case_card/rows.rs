use gpui::{AnyElement, Context, Div, Window, canvas, div, prelude::*, px};
use rust_i18n::t;

use super::{
    super::{Reader, dossier::Source, wire::MarkId},
    facts::{Correction, Line},
};
use crate::{
    attention::TextLink,
    shared::{
        palette::Palette,
        phrase::colon,
        ui::{Button, TypeScale, dp, inner_ring},
    },
};

/// Room for the names of the values.
const LABELS: f32 = 100.;

impl Reader {
    pub(super) fn rows(&self, lines: &[Line], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let lines = lines.iter().zip(0..);
        lines.map(|(line, id)| self.row(line, id, cx)).collect()
    }

    fn row(&self, line: &Line, id: MarkId, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let is_active = self.card.active() == Some(id) && line.source.is_some();
        let is_button = line.source.is_some() || line.correction.is_some();
        let note = |text: String| div().type_note().text_color(palette.muted).child(text);
        let wire = self.wire.clone();
        // The line ends at the name of the value.
        let place = canvas(
            |_, _, _| {},
            move |bounds, (), _, _| {
                if is_active {
                    wire.value(bounds);
                }
            },
        );
        let unseen = is_active.then(|| self.unseen(line, id, cx)).flatten();
        let value = div()
            .flex_1()
            .min_w_0()
            .child(line.value.clone())
            .children(line.quote.clone().map(note))
            .children(line.notes.iter().cloned().map(note))
            .children(self.doubt_about(line, id, cx));
        let row = div()
            .id(("fact", id))
            .relative()
            .mx(dp(-6.))
            .px(dp(6.))
            .py(dp(3.))
            .flex()
            .rounded(px(6.))
            .when(is_active, |this| this.bg(palette.selected))
            .child(place.absolute().inset_0().size_full())
            .child(
                div()
                    .w(dp(LABELS))
                    .flex_none()
                    .text_color(palette.muted)
                    .child(line.label.clone()),
            )
            .child(value);
        let row = if is_button {
            let (source, correction) = (line.source.clone(), line.correction);
            let has_source = source.is_some();
            row.role(gpui::Role::Button)
                .aria_label(colon(&line.label, &line.value))
                .cursor_pointer()
                .tab_index(0)
                .hover(|style| style.bg(palette.hover))
                .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                .on_hover(cx.listener(move |this, is_over: &bool, _, cx| {
                    if *is_over && has_source {
                        this.card.hovered = Some(id);
                    } else if this.card.hovered == Some(id) {
                        this.card.hovered = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.press(id, source.clone(), correction, window, cx);
                }))
                .into_any_element()
        } else {
            row.into_any_element()
        };
        div().child(row).children(unseen).into_any_element()
    }

    /// What may be a wrong date is confirmed or changed right here.
    fn doubt_about(&self, line: &Line, id: MarkId, cx: &Context<Self>) -> Option<Div> {
        if !line.is_doubtful || self.card.editing.is_some() {
            return None;
        }
        let at = self.case_file()?.case.content.due.as_ref()?.at?;
        let is_pinned = self.card.pinned == Some(id);
        let words = if is_pinned {
            t!("card.confirm_date")
        } else {
            t!("card.doubtful_date")
        };
        let reader = cx.weak_entity();
        let confirm = TextLink::new("date-is-right", t!("card.date_right"), {
            let reader = reader.clone();
            move |_, _, cx| {
                cx.stop_propagation();
                reader.update(cx, |this, cx| this.set_date(at, cx)).ok();
            }
        });
        let change = TextLink::new("date-is-wrong", t!("card.date_other"), {
            move |_, window, cx| {
                cx.stop_propagation();
                reader
                    .update(cx, |this, cx| this.correct(Correction::Date, window, cx))
                    .ok();
            }
        });
        let words = div()
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(words.into_owned());
        let links = div().flex().gap(dp(16.)).child(confirm).child(change);
        Some(div().child(words).child(links))
    }

    /// The first click shows where a value comes from, the second corrects it.
    fn press(
        &mut self,
        id: MarkId,
        source: Option<Source>,
        correction: Option<Correction>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_first = self.card.pinned != Some(id);
        self.card.editing = None;
        match (source, correction) {
            (Some(source), _) if is_first => {
                self.card.pinned = Some(id);
                self.show_source(id, &source, cx);
            }
            (_, Some(correction)) if self.session.read(cx).can_finish() => {
                self.card.pinned = Some(id);
                self.correct(correction, window, cx);
            }
            _ => self.card.pinned = None,
        }
        cx.notify();
    }

    fn show_source(&mut self, id: MarkId, source: &Source, cx: &mut Context<Self>) {
        self.wire.bring_into_sight(id);
        let thread = &self.session.read(cx).mail.thread;
        if thread.iter().any(|message| message.id == source.message) {
            self.unfolded.insert(source.message);
        } else {
            // The words stand in another conversation of the same case.
            let message = source.message;
            self.session
                .update(cx, |session, cx| session.open_message(message, cx));
        }
    }

    /// Said when the words cannot be marked where the user looks.
    fn unseen(
        &self,
        line: &Line,
        id: MarkId,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let message = line.source.as_ref()?.message;
        if !self.hides_words(message, id, cx) {
            return None;
        }
        let palette = Palette::of(cx);
        Some(
            div()
                .pl(dp(LABELS))
                .pb(dp(6.))
                .flex()
                .flex_col()
                .items_start()
                .gap(dp(6.))
                .type_note()
                .text_color(palette.muted)
                .child(t!("card.not_in_design").into_owned())
                .child(
                    Button::new(("as-text", id), t!("action.show_text"))
                        .small()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.wire.bring_into_sight(id);
                            this.show_as_text(message, cx);
                        })),
                ),
        )
    }
}
