//! What the list says beside its mailboxes: those that stay behind, and the
//! password that opens those of another program.

use gpui::{App, Div, FocusHandle, Focusable as _, div, prelude::*};
use letter_import::{SkipReason, SkippedAccount};
use rust_i18n::t;

use super::import_list::ImportList;
use crate::shared::{
    palette::Palette,
    ui::{TypeScale, dp},
};

/// A mailbox of another program that Letter cannot bring over.
pub struct NotTaken {
    pub name: String,
    pub reason: String,
}

impl NotTaken {
    fn new(SkippedAccount { name, reason }: &SkippedAccount) -> Self {
        let reason = match reason {
            SkipReason::Unencrypted => t!("import.skip.unencrypted"),
            SkipReason::Pop3 => t!("import.skip.pop3"),
            SkipReason::Unusable => t!("import.skip.unusable"),
        };
        Self {
            name: name.clone(),
            reason: reason.into_owned(),
        }
    }

    pub(super) fn sentence(&self) -> String {
        format!("{}: {}", self.name, self.reason)
    }
}

impl ImportList {
    pub fn not_taken(&self) -> Vec<NotTaken> {
        self.left_behind.iter().map(NotTaken::new).collect()
    }

    pub fn primary_focus(&self, cx: &App) -> FocusHandle {
        self.primary.focus_handle(cx)
    }

    /// The field for the primary password, and whether it was a wrong one.
    pub fn primary_part(&self, cx: &App) -> Div {
        let palette = Palette::of(cx);
        let programs = self.sealed_sources.join(", ");
        let hint = if self.is_primary_wrong {
            div()
                .text_color(palette.signal)
                .child(t!("import.primary_wrong", source = programs).into_owned())
        } else {
            div()
                .text_color(palette.muted)
                .child(t!("import.primary_hint", source = programs).into_owned())
        };
        div()
            .max_w(dp(400.))
            .flex()
            .flex_col()
            .gap(dp(4.))
            .child(
                div()
                    .type_note()
                    .text_color(palette.muted)
                    .child(t!("import.primary_label", source = programs).into_owned()),
            )
            .child(self.primary.clone())
            .child(hint.type_note())
    }
}
