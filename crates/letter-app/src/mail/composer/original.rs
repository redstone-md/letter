//! The mail that is answered or passed on, below the signature.

use gpui::{Context, Div, div, prelude::*};

use super::Composer;
use crate::{
    mail::writing::{Editor, FoldedOriginal},
    shared::ui::dp,
};

impl Composer {
    pub(super) fn original(&self, cx: &Context<Self>) -> Option<Div> {
        let original = self.base.as_ref()?.draft.original.as_ref()?;
        let this = cx.entity().downgrade();
        let line = FoldedOriginal::new(original, self.tools.shows_original, move |act, _, cx| {
            this.update(cx, |this, cx| this.change_original(act, cx))
                .ok();
        });
        Some(div().pt(dp(12.)).child(line))
    }
}
