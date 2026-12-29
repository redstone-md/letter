use gpui::{AnyElement, Context, div, prelude::*, px};
use rust_i18n::t;

use super::Workspace;
use crate::{
    session::writing::WayOut,
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, dp},
    },
};

/// More of them stand behind a number.
const SHOWN: usize = 2;

impl Workspace {
    /// Letters that did not go out, on every page and until the user decided.
    /// Nobody may believe that they were sent.
    pub(super) fn outbox_line(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let stuck = self.session.read(cx).stuck_letters();
        let unsaved: Vec<_> = self.unsaved_lines(cx);
        let more = stuck.len().saturating_sub(SHOWN);
        let lines: Vec<_> = stuck
            .into_iter()
            .take(SHOWN)
            .enumerate()
            .map(|(index, letter)| {
                let id = letter.id;
                let as_main = matches!(letter.way_out, WayOut::SendAsMain(_));
                let release = match letter.way_out {
                    WayOut::Send => Some(t!("action.send")),
                    WayOut::SendAgain => Some(t!("outbox.send_again")),
                    WayOut::TryAgain => Some(t!("outbox.try_again")),
                    WayOut::SendAsMain(address) => Some(t!("outbox.send_as", address = address)),
                    WayOut::Wait => None,
                };
                let release = release.map(|label| {
                    Button::new(("release", index), label.into_owned())
                        .small()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.update(cx, |session, cx| {
                                if as_main {
                                    session.send_as_main(id, cx);
                                } else {
                                    session.release(id, cx);
                                }
                            });
                        }))
                });
                let open = Button::new(("recall", index), t!("outbox.open"))
                    .small()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update(cx, |session, cx| session.recall(id, cx));
                    }));
                let actions = div().flex().flex_none().gap(dp(6.)).children(release);
                FaultLine::new(letter.words).action(actions.child(open))
            })
            .collect();
        (!lines.is_empty() || !unsaved.is_empty()).then(|| {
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
                .children(lines)
                .when(more > 0, |this| {
                    this.child(
                        div()
                            .px(px(12.))
                            .child(t!("outbox.more", count = more).into_owned()),
                    )
                })
                .into_any_element()
        })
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
