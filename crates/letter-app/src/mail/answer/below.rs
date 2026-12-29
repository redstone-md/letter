//! What goes out below an answer: the signature and the quoted mail. Each is
//! one line that opens, so nobody finds out from the other side.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::{Answer, Place};
use crate::{
    mail::writing::{FoldedOriginal, OriginalAct},
    session::writing::LetterFile,
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, icon, inner_ring},
    },
};

impl Answer {
    /// The signature follows the address that the answer leaves from.
    pub(super) fn follow_sender(&mut self, cx: &mut Context<Self>) {
        if self.place == Place::Reader {
            let sender = self.sender.read(cx).address(cx);
            let usual = self.session.read(cx).signature_of(&sender);
            self.signature.follow(usual, cx);
        }
    }

    /// Shows the signature that a letter begins with, or was left with.
    pub(super) fn show_signature(&mut self, cx: &mut Context<Self>) {
        self.signature.clear(cx);
        self.follow_sender(cx);
        let draft = self.base.as_ref().map(|base| &base.draft);
        let own = draft.and_then(|draft| draft.signature.clone());
        if let Some(own) = own.filter(|_| self.place == Place::Reader) {
            self.signature.write(&own, cx);
        }
    }

    pub(super) fn below(&self, cx: &Context<Self>) -> Option<Div> {
        if self.place == Place::Chat {
            return None;
        }
        let signature = self.signature.is_known(cx).then(|| self.signature_line(cx));
        let original = self.base.as_ref();
        let original = original.and_then(|base| base.draft.original.as_ref());
        let original = original.map(|original| {
            let this = cx.entity().downgrade();
            FoldedOriginal::new(original, self.shows_original, move |act, _, cx| {
                this.update(cx, |this, cx| this.change_original(act, cx))
                    .ok();
            })
        });
        (signature.is_some() || original.is_some())
            .then(|| {
                div()
                    .id("below-answer")
                    .w_full()
                    .max_h(dp(180.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .type_body()
                    .text_color(Palette::of(cx).muted)
                    .children(signature)
                    .children(original)
            })
            .map(|below| div().w_full().child(below))
    }

    fn signature_line(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let mut lines = self.signature.text(cx).lines();
        let words = match lines.find(|line| !line.trim().is_empty()) {
            Some(first) => t!("compose.signed", signature = first.trim()),
            None => t!("compose.unsigned"),
        };
        let words = words.into_owned();
        let arrow = if self.shows_signature {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let fold = div()
            .id("fold-signature")
            .role(gpui::Role::Button)
            .aria_expanded(self.shows_signature)
            .aria_label(words.clone())
            .h(dp(28.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .cursor_pointer()
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_signature = !this.shows_signature;
                cx.notify();
            }))
            .child(icon(arrow, dp(16.), palette.muted))
            .child(div().min_w_0().truncate().child(words));
        let field = self
            .shows_signature
            .then(|| div().pl(dp(22.)).child(self.signature.field().clone()));
        div().flex().flex_col().child(fold).children(field)
    }

    fn change_original(&mut self, act: OriginalAct, cx: &mut Context<Self>) {
        if act == OriginalAct::Fold {
            self.shows_original = !self.shows_original;
            return cx.notify();
        }
        let base = self.base.as_mut();
        if base.is_some_and(|base| act.change(&mut base.draft.original)) {
            let mut files = self.files.read(cx).files();
            files.retain(LetterFile::is_attached);
            self.files.update(cx, |tray, cx| tray.fill(files, cx));
            self.keep(cx);
        }
    }
}
