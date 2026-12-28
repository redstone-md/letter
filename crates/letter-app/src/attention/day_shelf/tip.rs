//! What stands above the sheet under the pointer.

use gpui::{Context, Div, FontWeight, div, prelude::*, px};
use letter_core::Place;
use letter_mail::MessageId;
use rust_i18n::t;

use super::{DayShelf, legend::word};
use crate::shared::{
    dates::DateLabel,
    palette::Palette,
    plural::plural,
    ui::{TypeScale, dp},
};

/// Who wrote a mail and what about. Read when the pointer comes to it.
pub(super) struct Tip {
    id: MessageId,
    who: String,
    subject: String,
}

impl DayShelf {
    pub(super) fn read_tip(&mut self, cx: &mut Context<Self>) {
        let Some(mark) = self.mark.as_ref().filter(|mark| mark.mails.len() == 1) else {
            self.reading = None;
            return;
        };
        let id = self.mail_of(mark).id;
        let store = self.session.read(cx).services.store.clone();
        let reading = cx.background_spawn(async move { store.message(id) });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let message = match reading.await {
                Ok(message) => message,
                // The time and the place stand there without it.
                Err(error) => return tracing::warn!(%error, "a mail of the shelf is not there"),
            };
            this.update(cx, |this, cx| {
                this.tip = Some(Tip {
                    id,
                    who: message.from.display_name().to_owned(),
                    subject: message.subject,
                });
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn tip_line(&self, cx: &Context<Self>) -> Option<Div> {
        let mark = self.mark.as_ref()?;
        let place = self.place.borrow();
        let index = place.plan.mark_of(mark.mails.start)?;
        let palette = Palette::of(cx);
        let mail = self.mail_of(mark);
        let first = DateLabel::new(self.mails[mark.mails.start].at).time();
        let last = DateLabel::new(self.mails[mark.mails.end - 1].at).time();
        let (who, subject, rest) = if mark.mails.len() > 1 {
            let count = plural("shelf.mails", mark.mails.len() as u64);
            (count, String::new(), format!("{first} – {last}"))
        } else {
            // Another mail's words would be wrong; they come in a moment.
            let tip = self.tip.as_ref().filter(|tip| tip.id == mail.id);
            let (who, subject) = tip.map_or_else(Default::default, |tip| {
                let subject = if tip.subject.trim().is_empty() {
                    t!("mail.no_subject").into_owned()
                } else {
                    tip.subject.clone()
                };
                (tip.who.clone(), subject)
            });
            (who, subject, format!("{first}, {}", said(mail.place)))
        };
        let width = place.bounds.size.width;
        let middle = place.middle(index);
        let line = div()
            .absolute()
            .top(dp(-8.))
            .max_w(width * 0.62)
            .h(dp(26.))
            .px(dp(10.))
            .flex()
            .items_center()
            .gap(dp(6.))
            .rounded(px(6.))
            .overflow_hidden()
            .bg(palette.note)
            .text_color(gpui::white())
            .type_body()
            .whitespace_nowrap()
            .when(!who.is_empty(), |line| {
                line.child(
                    div()
                        .flex_none()
                        .max_w(dp(240.))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(who),
                )
            })
            .when(!subject.is_empty(), |line| {
                line.child(div().min_w_0().truncate().child(subject))
            })
            .child(div().flex_none().opacity(0.8).child(rest));
        Some(if middle > width * 0.5 {
            line.right((width - middle - px(12.)).max(px(0.)))
        } else {
            line.left((middle - px(12.)).max(px(0.)))
        })
    }
}

fn said(place: Place) -> String {
    word(place, 1)
}
