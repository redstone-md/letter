use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp},
};
use crate::shared::{
    motion,
    palette::Palette,
    patience::{Patience, Sign},
};

const MARK: f32 = 16.;

/// Says that something is done whose end is not known. A postmark that is being
/// put on: the ring stands, and the stronger part of it turns. Where nothing may
/// move it is still a postmark.
#[derive(IntoElement)]
pub struct Working {
    id: ElementId,
    words: SharedString,
    ground: Ground,
    is_silent: bool,
    is_stacked: bool,
    is_of_a_server: bool,
    wait: Wait,
}

#[derive(Clone, Copy)]
enum Ground {
    Paper,
    Desk,
    Note,
}

enum Wait {
    /// Whoever draws it has waited.
    Over,
    Silent,
    Patient,
    /// Something else stands here before and after it.
    InPlace {
        waits: bool,
        still: AnyElement,
    },
}

impl Working {
    pub fn new(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            words: words.into(),
            ground: Ground::Paper,
            is_silent: false,
            is_stacked: false,
            is_of_a_server: false,
            wait: Wait::Over,
        }
    }

    /// On the desk around the sheet.
    pub fn on_desk(mut self) -> Self {
        self.ground = Ground::Desk;
        self
    }

    /// On a notice in the title bar.
    pub fn on_note(mut self) -> Self {
        self.ground = Ground::Note;
        self
    }

    /// Whoever draws it heard nothing for a long time.
    pub fn standing(mut self) -> Self {
        self.wait = Wait::Silent;
        self
    }

    /// Only the mark, where the words stand beside it already. A screen reader
    /// says them all the same.
    pub fn silent_words(mut self) -> Self {
        self.is_silent = true;
        self
    }

    /// The words below the mark, in the middle of an empty pane.
    pub fn stacked(mut self) -> Self {
        self.is_stacked = true;
        self
    }

    /// Keeps its room and shows nothing until the wait is worth a sign. Only
    /// for a sign whose place the content takes.
    pub fn patient(mut self) -> Self {
        self.wait = Wait::Patient;
        self
    }

    /// Takes the place of `still`, which has the same size, while something
    /// `waits` long enough. It has to be drawn without a wait too, so that the
    /// sign can stay until it was seen.
    pub fn in_place_of(mut self, waits: bool, still: impl IntoElement) -> Self {
        self.wait = Wait::InPlace {
            waits,
            still: still.into_any_element(),
        };
        self
    }

    /// Nothing turns for a server that does not answer.
    pub fn of_a_server(mut self) -> Self {
        self.is_of_a_server = true;
        self
    }

    fn sign(&self, window: &mut Window, cx: &mut App) -> Sign {
        let (waits, is_replaced) = match &self.wait {
            Wait::Over => return Sign::Shown,
            Wait::Silent => return Sign::Silent,
            Wait::Patient => (true, true),
            Wait::InPlace { waits, .. } => (*waits, false),
        };
        let is_of_a_server = self.is_of_a_server;
        let id = ElementId::NamedChild(Arc::new(self.id.clone()), "patience".into());
        let patience = window.use_keyed_state(id, cx, |_, _| {
            let patience = Patience::default();
            let patience = match is_replaced {
                true => patience.replaced(),
                false => patience,
            };
            match is_of_a_server {
                true => patience.of_a_server(),
                false => patience,
            }
        });
        patience.update(cx, |patience, cx| patience.sign(waits, cx))
    }
}

impl RenderOnce for Working {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let sign = self.sign(window, cx);
        if let (Wait::InPlace { still, .. }, Sign::None | Sign::Silent) = (self.wait, sign) {
            return still;
        }
        let palette = Palette::of(cx);
        let size = dp(MARK);
        let white = gpui::white();
        let (ring, arc, words) = match self.ground {
            Ground::Paper => (palette.border_strong, palette.ink, palette.muted),
            // A line is too faint for a ring so small.
            Ground::Desk => (
                palette.desk_muted.opacity(0.45),
                palette.desk_text,
                palette.desk_muted,
            ),
            Ground::Note => (white.opacity(0.35), white, white),
        };
        let arc = (sign == Sign::Shown).then(|| {
            let arc = icon(IconName::PostmarkArc, size, arc);
            motion::waiting(arc, window, cx).absolute().top_0().left_0()
        });
        let mark = div()
            .relative()
            .size(size)
            .flex_none()
            .child(icon(IconName::Postmark, size, ring))
            .children(arc);
        let whole = div()
            .id(self.id)
            .role(gpui::Role::ProgressIndicator)
            .aria_label(self.words.clone())
            .flex()
            .items_center()
            .text_color(words);
        let words = (!self.is_silent).then_some(self.words);
        let whole = if self.is_stacked {
            whole
                .flex_col()
                .gap(dp(16.))
                // The icon of an empty pane is larger.
                .pt(dp(4.))
                .type_body()
                .child(mark)
                .children(words.map(|words| div().max_w(px(360.)).text_center().child(words)))
        } else {
            whole.gap(dp(8.)).type_note().child(mark).children(words)
        };
        if sign == Sign::None {
            return whole.invisible().into_any_element();
        }
        whole.debug_selector(|| "working".into()).into_any_element()
    }
}
