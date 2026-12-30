use gpui::{AnyElement, Context, div, prelude::*};
use rust_i18n::t;

use super::Workspace;
use crate::{
    mail::{stopped_line, wishes_line},
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, dp},
    },
};

/// More of them stand behind a button.
const SHOWN: usize = 2;
/// The highest list of all of them. The page above stays in sight.
const LIST: f32 = 240.;

impl Workspace {
    /// Letters that did not go out and newsletters that are not left, on every
    /// page and until the user decided. Nobody may believe that they were sent.
    pub(super) fn outbox_line(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let stuck = self.session.read(cx).stuck_letters();
        let unsaved: Vec<_> = self.unsaved_lines(cx);
        let wishes = wishes_line(&self.session, cx);
        let shown = if self.shows_all_stopped {
            usize::MAX
        } else {
            SHOWN
        };
        let kinds = [stuck.len(), wishes.len()];
        let hidden: usize = kinds.iter().map(|count| count.saturating_sub(shown)).sum();
        let can_fold = kinds.iter().any(|count| *count > SHOWN);
        let letters = stuck.into_iter().take(shown).enumerate();
        let lines: Vec<_> = letters
            .map(|(index, letter)| stopped_line(&self.session, letter, index, cx))
            .collect();
        if lines.is_empty() && unsaved.is_empty() && wishes.is_empty() {
            return None;
        }
        let fold = can_fold.then(|| {
            let label = match hidden {
                0 => t!("outbox.less").into_owned(),
                hidden => t!("outbox.more", count = hidden).into_owned(),
            };
            let fold = Button::new("all-stopped", label).small();
            div()
                .flex()
                .child(fold.on_click(cx.listener(|this, _, _, cx| {
                    this.shows_all_stopped = !this.shows_all_stopped;
                    cx.notify();
                })))
        });
        Some(
            div()
                .flex_none()
                .px(dp(12.))
                .py(dp(8.))
                .flex()
                .flex_col()
                .gap(dp(4.))
                .border_t_1()
                .border_color(Palette::of(cx).border)
                .children(unsaved)
                .child(
                    div()
                        .id("stopped-letters")
                        .max_h(dp(LIST))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(dp(4.))
                        .children(wishes.into_iter().take(shown))
                        .children(lines),
                )
                .children(fold)
                .into_any_element(),
        )
    }

    /// Letters that stand only in memory.
    fn unsaved_lines(&self, cx: &Context<Self>) -> Vec<FaultLine> {
        let unsaved = self.session.read(cx).writing.unsaved_subjects();
        let lines = unsaved.into_iter().enumerate().map(|(index, subject)| {
            let open = Button::new(("open-unsaved", index), t!("outbox.open_letter"))
                .small()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.update(cx, |session, cx| session.open_unsaved(index, cx));
                }));
            FaultLine::new(t!("outbox.not_saved", subject = subject).into_owned()).action(open)
        });
        lines.collect()
    }
}
