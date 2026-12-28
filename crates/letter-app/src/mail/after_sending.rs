//! What becomes of the case when the answer is out, said before it is sent
//! (section 5.4).

use gpui::{Context, Div, div, prelude::*};
use letter_attention::CaseState;
use rust_i18n::t;

use super::Reader;
use crate::{
    session::{
        attention::PATIENCE,
        writing::{AfterSending, CaseEnd},
    },
    shared::{
        calendar::in_working_days,
        dates::DateLabel,
        palette::Palette,
        ui::{Chip, TypeScale, dp},
    },
};

impl Reader {
    fn ends(&self) -> Option<[AfterSending; 2]> {
        let file = self.dossier.as_ref()?.case.as_ref()?;
        let is_open = file.case.state == CaseState::NeedsMe;
        is_open.then(|| AfterSending::choices(&file.case.content))
    }

    /// What the user chose, else the usual end of such a case.
    fn after_sending(&self) -> Option<AfterSending> {
        let usual = self.ends()?[0];
        Some(self.after.unwrap_or(usual))
    }

    pub(super) fn case_end(&self) -> Option<CaseEnd> {
        let after = self.after_sending()?;
        let case = self.dossier.as_ref()?.case.as_ref()?.case.id;
        Some(CaseEnd { case, after })
    }

    pub(super) fn after_line(&self, cx: &Context<Self>) -> Option<Div> {
        let choices = self.ends()?;
        let current = self.after_sending()?;
        let chips = choices.into_iter().map(|choice| {
            let (id, words) = match choice {
                AfterSending::Close => ("after-close", t!("reply.close")),
                AfterSending::Keep => ("after-keep", t!("reply.keep")),
                AfterSending::Wait => {
                    let date = DateLabel::new(in_working_days(PATIENCE)).moment();
                    ("after-wait", t!("reply.wait", date = date))
                }
            };
            let choose = cx.listener(move |this: &mut Self, _, _, cx| {
                this.after = Some(choice);
                this.settle_case_end(cx);
                cx.notify();
            });
            Chip::new(id, words.into_owned(), choice == current, choose)
        });
        Some(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(dp(4.))
                .child(
                    div()
                        .pr(dp(4.))
                        .type_note()
                        .text_color(Palette::of(cx).muted)
                        .child(t!("reply.after").into_owned()),
                )
                .children(chips),
        )
    }
}
