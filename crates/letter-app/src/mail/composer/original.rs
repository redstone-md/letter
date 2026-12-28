//! The mail that is answered or passed on, folded below the signature.

use gpui::{Context, Div, SharedString, div, prelude::*};
use letter_mail::Original;
use rust_i18n::t;

use super::Composer;
use crate::{
    attention::TextLink,
    session::writing::LetterFile,
    shared::{
        palette::Palette,
        plural::plural,
        ui::{IconName, Tick, TypeScale, dp, icon, inner_ring},
    },
};

/// Of the unfolded text; the whole of it goes along.
const SHOWN_LINES: usize = 200;

impl Composer {
    /// What stands below the signature, one line until it is unfolded.
    pub(super) fn original(&self, cx: &Context<Self>) -> Option<Div> {
        let original = self.base.as_ref()?.draft.original.as_ref()?;
        let (title, text) = match original {
            Original::Quoted(text) => ("compose.quoted", Some(text)),
            Original::Forwarded(text) => ("compose.forwarded", Some(text)),
            Original::Attached(file) => {
                let name = t!("compose.attached", name = file.name).into_owned();
                return Some(self.original_line(name, None, cx));
            }
        };
        let text = text?;
        let lines = plural(title, text.text.lines().count() as u64);
        let has_design = text.html.is_some();
        let design = has_design.then(|| {
            let tick = Tick::new(
                "with-design",
                t!("compose.with_design").into_owned(),
                true,
                cx.listener(|this, _, _, cx| this.drop_design(cx)),
            );
            let line = div().flex().items_center().gap(dp(6.)).child(tick);
            line.child(t!("compose.with_design").into_owned())
        });
        let words = self.shows_original.then(|| {
            let shown = text.text.lines().take(SHOWN_LINES);
            let shown = shown.collect::<Vec<_>>().join("\n");
            div()
                .pl(dp(22.))
                .type_note()
                .text_color(Palette::of(cx).muted)
                .child(SharedString::from(format!("{}\n\n{shown}", text.intro)))
        });
        let line = self.original_line(lines, design.map(IntoElement::into_any_element), cx);
        Some(line.children(words))
    }

    fn original_line(
        &self,
        words: String,
        design: Option<gpui::AnyElement>,
        cx: &Context<Self>,
    ) -> Div {
        let palette = Palette::of(cx);
        let arrow = if self.shows_original {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let fold = div()
            .id("fold-original")
            .role(gpui::Role::Button)
            .aria_expanded(self.shows_original)
            .aria_label(words.clone())
            .h(dp(28.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_original = !this.shows_original;
                cx.stop_propagation();
                cx.notify();
            }))
            .child(icon(arrow, dp(16.), palette.muted))
            .child(words);
        let remove = TextLink::new(
            "remove-original",
            t!("compose.remove_original"),
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.remove_original(cx);
            }),
        );
        let line = div()
            .flex()
            .items_center()
            .gap(dp(16.))
            .child(fold)
            .children(design)
            .child(remove);
        div().pt(dp(12.)).flex().flex_col().gap(dp(4.)).child(line)
    }

    fn remove_original(&mut self, cx: &mut Context<Self>) {
        if let Some(base) = &mut self.base {
            base.draft.original = None;
        }
        self.drop_pictures(cx);
    }

    fn drop_design(&mut self, cx: &mut Context<Self>) {
        let base = self.base.as_mut();
        if let Some(Original::Quoted(text) | Original::Forwarded(text)) =
            base.and_then(|base| base.draft.original.as_mut())
        {
            text.html = None;
        }
        self.drop_pictures(cx);
    }

    /// Pictures and the whole message belong to what was taken away.
    fn drop_pictures(&mut self, cx: &mut Context<Self>) {
        let mut files = self.files.read(cx).files();
        files.retain(LetterFile::is_attached);
        self.files.update(cx, |tray, cx| tray.fill(files, cx));
        self.keep(cx);
    }
}
