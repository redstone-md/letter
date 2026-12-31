//! What a server or this computer answered, in the place of the steps.

use gpui::{App, Context, Div, FontWeight, div, prelude::*, px};
use letter_accounts::{AppPassword, MailProvider};
use letter_mail::FailureKind;
use rust_i18n::t;

use super::{Welcome, guide::instruction};
use crate::{
    accounts::USUAL_CHECKS,
    session::Refusal,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, icon},
        web_page::open_page,
    },
};

/// From the second refused password on, the page of the service helps more than
/// the list that did not.
const STUBBORN: u8 = 2;

impl Welcome {
    /// Whether an answer stands where the steps were.
    pub(super) fn hides_steps(&self, cx: &App) -> bool {
        let standing = self.form.read(cx).standing(cx);
        let is_answered = standing.refusal.is_some_and(|it| it.kind.is_some());
        is_answered && !self.shows_steps && !standing.is_checking
    }

    pub(super) fn trouble(&self, cx: &Context<Self>) -> Div {
        let standing = self.form.read(cx).standing(cx);
        let Some(refusal) = standing.refusal else {
            return div();
        };
        let words = |title: &str, lead: &str| (t!(title).into_owned(), t!(lead).into_owned());
        let (title, lead) = match refusal.kind {
            _ if refusal.is_login => {
                return self.refused(refusal, standing.refusals, standing.provider, cx);
            }
            Some(FailureKind::Offline) => words("welcome.offline.title", "welcome.offline.lead"),
            Some(
                FailureKind::Timeout | FailureKind::SlowedDown | FailureKind::TooManyConnections,
            ) => words("welcome.silent.title", "welcome.silent.lead"),
            Some(FailureKind::ServerNotFound) => words("welcome.lost.title", "welcome.lost.lead"),
            _ => (
                t!("welcome.fault.title").into_owned(),
                refusal.words.clone(),
            ),
        };
        let steps = div().mt(dp(14.)).flex().child(self.steps_again(cx));
        answer(title, lead, cx).child(steps)
    }

    fn refused(
        &self,
        refusal: &Refusal,
        refusals: u8,
        provider: Option<&'static MailProvider>,
        cx: &Context<Self>,
    ) -> Div {
        let palette = Palette::of(cx);
        let host = self.form.read(cx).host(cx);
        let service = provider.map_or(host, |it| it.name.to_owned());
        let guide = provider.and_then(|it| it.guide);
        let checks = guide.map_or(&USUAL_CHECKS[..], |guide| guide.checks);
        let checks = checks.iter().enumerate().map(|(index, key)| {
            div()
                .mt(dp(10.))
                .flex()
                .gap(dp(10.))
                .child(
                    div()
                        .w(dp(14.))
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child((index + 1).to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(instruction(t!(*key).into_owned())),
                )
        });
        let help = guide.map(|guide| {
            let words = t!("welcome.refused.help", service = service);
            Button::new("help-page", words)
                .icon(IconName::ExternalLink)
                .on_click(move |_, _, cx| open_page(guide.help, cx))
        });
        let (first, last) = if refusals >= STUBBORN {
            (help, None)
        } else {
            (None, help.map(Button::quiet))
        };
        let new = match provider.map(|it| it.app_password) {
            Some(AppPassword::Always(page) | AppPassword::WithTwoSteps(page)) => Some(
                Button::new("new-password", t!("welcome.refused.new"))
                    .icon(IconName::ExternalLink)
                    .on_click(move |_, _, cx| open_page(page, cx)),
            ),
            _ => None,
        };
        let said = refusal.answer.clone().filter(|it| !it.trim().is_empty());
        let said = said.map(|words| {
            div()
                .mt(dp(12.))
                .type_note()
                .text_color(palette.muted)
                .child(t!("welcome.refused.server", words = words).into_owned())
        });
        let lead = t!("welcome.refused.lead").into_owned();
        let title = t!("welcome.refused.title", service = service).into_owned();
        answer(title, lead, cx)
            .children(checks)
            .child(
                div()
                    .mt(dp(14.))
                    .flex()
                    .flex_wrap()
                    .gap(dp(8.))
                    .children(first)
                    .children(new)
                    .child(self.steps_again(cx))
                    .children(last),
            )
            .children(said)
    }

    fn steps_again(&self, cx: &Context<Self>) -> Button {
        Button::new("steps", t!("welcome.refused.steps")).on_click(cx.listener(|this, _, _, cx| {
            this.shows_steps = true;
            cx.notify();
        }))
    }
}

/// The box around an answer. Red is never alone: an icon and words say it too.
fn answer(title: String, lead: String, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let head = div()
        .id("answer")
        .role(gpui::Role::Alert)
        .aria_label(format!("{title}. {lead}"))
        .flex()
        .items_center()
        .gap(dp(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(IconName::Alert, dp(16.), palette.signal))
        .child(div().flex_1().min_w_0().child(title));
    div()
        .p(dp(16.))
        .rounded(px(10.))
        .bg(palette.signal_background)
        .child(head)
        .child(div().mt(dp(4.)).child(lead))
}
