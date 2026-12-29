//! The mail that is answered or passed on, below the signature.

use gpui::{Context, Div, div, prelude::*};

use super::Composer;
use crate::{
    mail::writing::{FoldedOriginal, OriginalAct},
    session::writing::LetterFile,
    shared::ui::dp,
};

impl Composer {
    pub(super) fn original(&self, cx: &Context<Self>) -> Option<Div> {
        let original = self.base.as_ref()?.draft.original.as_ref()?;
        let this = cx.entity().downgrade();
        let line = FoldedOriginal::new(original, self.shows_original, move |act, _, cx| {
            this.update(cx, |this, cx| this.change_original(act, cx))
                .ok();
        });
        Some(div().pt(dp(12.)).child(line))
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
