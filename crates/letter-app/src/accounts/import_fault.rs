//! What stands under a mailbox of another program that was not accepted.

use gpui::{Context, Div, div, prelude::*};
use letter_accounts::{AppPassword, MailProvider};
use rust_i18n::t;

use super::{
    import_candidate::Candidate,
    import_list::{EditByHand, ImportList},
    import_words::note,
    refused::advice,
};
use crate::{
    attention::TextLink,
    shared::{palette::Palette, ui::dp, web_page::open_page},
};

impl ImportList {
    pub(super) fn fault(&self, index: usize, known: &Candidate, cx: &Context<Self>) -> Option<Div> {
        let fault = known.fault.as_ref()?;
        let provider = MailProvider::of_account(&known.account);
        let account = known.account.clone();
        let brought = self.brought(&account.id);
        // Servers that refused a password are the right ones, but the name may
        // be missing.
        let hides_login = provider.is_some_and(|it| it.hides_login_of(&account.address));
        let has_servers = known.service.is_password() && !fault.is_login;
        let form = (has_servers || hides_login).then(|| {
            TextLink::new(
                ("by-hand", index),
                t!("import.by_hand"),
                cx.listener(move |_, _, _, cx| {
                    cx.emit(EditByHand(account.clone(), brought.clone()))
                }),
            )
        });
        let line = note(cx)
            .text_color(Palette::of(cx).signal)
            .child(div().min_w_0().child(fault.words.clone()))
            .children(form);
        let help = fault.answer.is_some().then(|| {
            let details = cx.listener(move |this, _, _, cx| {
                if let Some(known) = this.candidates.get_mut(index) {
                    known.shows_answer = !known.shows_answer;
                }
                cx.notify();
            });
            let id = ("advice", index);
            advice(id, provider, fault, known.shows_answer, details, cx)
                .pl(dp(26.))
                .pb(dp(8.))
        });
        Some(div().child(line).children(help))
    }

    /// Where the password that this service takes is made.
    pub(super) fn app_password(
        &self,
        index: usize,
        known: &Candidate,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let provider = MailProvider::of_account(&known.account)?;
        let page = match provider.app_password {
            _ if known.password.is_none() => return None,
            AppPassword::Never => return None,
            AppPassword::WithTwoSteps(page) | AppPassword::Always(page) => page,
        };
        let link = TextLink::new(
            ("make-password", index),
            t!("account.app_password_open"),
            move |_, _, cx| open_page(page, cx),
        );
        Some(
            note(cx)
                .child(t!("import.app_password").into_owned())
                .child(link),
        )
    }
}
