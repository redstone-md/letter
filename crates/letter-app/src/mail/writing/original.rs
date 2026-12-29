//! The mail that is answered or passed on: one line below the letter, until it
//! is unfolded.

use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*};
use letter_mail::Original;
use rust_i18n::t;

use crate::{
    attention::TextLink,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{IconName, Tick, TypeScale, dp, icon, inner_ring},
    },
};

/// Of the unfolded text; the whole of it goes along.
const SHOWN_LINES: usize = 200;

/// What the user does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginalAct {
    Fold,
    Remove,
    /// Only its words go along.
    DropDesign,
}

impl OriginalAct {
    /// Changes the letter. Pictures belong to what this takes away: true when
    /// they have to go as well.
    pub fn change(self, original: &mut Option<Original>) -> bool {
        match (self, original) {
            (Self::Fold, _) => false,
            (Self::Remove, original) => original.take().is_some(),
            (Self::DropDesign, Some(Original::Quoted(text) | Original::Forwarded(text))) => {
                text.html.take().is_some()
            }
            (Self::DropDesign, _) => false,
        }
    }
}

type Act = Rc<dyn Fn(OriginalAct, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct FoldedOriginal {
    words: String,
    /// The lines of it, when it has any that can be shown.
    text: Option<String>,
    has_design: bool,
    is_open: bool,
    act: Act,
}

impl FoldedOriginal {
    pub fn new(
        original: &Original,
        is_open: bool,
        act: impl Fn(OriginalAct, &mut Window, &mut App) + 'static,
    ) -> Self {
        let (title, text) = match original {
            Original::Quoted(text) => ("compose.quoted", text),
            Original::Forwarded(text) => ("compose.forwarded", text),
            Original::Attached(file) => {
                return Self {
                    words: t!("compose.attached", name = file.name).into_owned(),
                    text: None,
                    has_design: false,
                    is_open,
                    act: Rc::new(act),
                };
            }
        };
        let shown = is_open.then(|| {
            let lines: Vec<_> = text.text.lines().take(SHOWN_LINES).collect();
            format!("{}\n\n{}", text.intro, lines.join("\n"))
        });
        Self {
            words: plural(title, text.text.lines().count() as u64),
            text: shown,
            has_design: text.html.is_some(),
            is_open,
            act: Rc::new(act),
        }
    }
}

impl RenderOnce for FoldedOriginal {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let on = |what: OriginalAct| {
            let act = self.act.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                act(what, window, cx);
            }
        };
        let arrow = if self.is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let fold = div()
            .id("fold-original")
            .role(gpui::Role::Button)
            .aria_expanded(self.is_open)
            .aria_label(self.words.clone())
            .h(dp(28.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(on(OriginalAct::Fold))
            .child(icon(arrow, dp(16.), palette.muted))
            .child(self.words.clone());
        let design = self.has_design.then(|| {
            let words = t!("compose.with_design").into_owned();
            let act = self.act.clone();
            let tick = Tick::new(
                "with-design",
                words.clone(),
                true,
                move |_, window: &mut Window, cx: &mut App| {
                    act(OriginalAct::DropDesign, window, cx);
                },
            );
            let line = div().flex().items_center().gap(dp(6.));
            line.child(tick).child(words)
        });
        let remove = TextLink::new(
            "remove-original",
            t!("compose.remove_original"),
            on(OriginalAct::Remove),
        );
        let line = div()
            .flex()
            .items_center()
            .gap(dp(16.))
            .child(fold)
            .children(design)
            .child(remove);
        let words = self.text.map(|text| {
            div()
                .pl(dp(22.))
                .type_note()
                .text_color(palette.muted)
                .child(SharedString::from(text))
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(4.))
            .child(line)
            .children(words)
    }
}
