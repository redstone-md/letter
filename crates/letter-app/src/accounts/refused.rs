//! What went wrong at the login, and what to look at, beside the password.

use gpui::{App, ClickEvent, Context, Div, ElementId, Stateful, Window, div, prelude::*, px};
use letter_accounts::MailProvider;
use rust_i18n::t;

use super::AccountForm;
use crate::{
    attention::TextLink,
    session::Refusal,
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, icon},
        web_page::open_page,
    },
};

/// For services that Letter knows nothing more about.
pub const USUAL_CHECKS: [&str; 3] = [
    "service.other.check.password",
    "service.other.check.app_password",
    "service.other.check.name",
];

impl AccountForm {
    pub(super) fn refused_part(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let palette = Palette::of(cx);
        let refusal = self.refusal.as_ref()?;
        let details = cx.listener(|this, _, _, cx| {
            this.shows_answer = !this.shows_answer;
            cx.notify();
        });
        let head = div()
            .flex()
            .gap(dp(8.))
            .child(
                div()
                    .pt(dp(2.))
                    .child(icon(IconName::Alert, dp(16.), palette.signal)),
            )
            .child(div().flex_1().min_w_0().child(refusal.words.clone()));
        Some(
            div()
                .id("refusal")
                .role(gpui::Role::Alert)
                .aria_label(refusal.words.clone())
                .p(dp(12.))
                .flex()
                .flex_col()
                .gap(dp(8.))
                .rounded(px(7.))
                .bg(palette.signal_background)
                .type_body()
                .child(head)
                .children(refusal.answer.is_some().then(|| {
                    advice(
                        "refused",
                        self.provider(cx),
                        refusal,
                        self.shows_answer,
                        details,
                        cx,
                    )
                    .pl(dp(24.))
                })),
        )
    }
}

/// What to check, in order, with the page of the service and the words of its
/// server.
pub(super) fn advice(
    id: impl Into<ElementId>,
    provider: Option<&'static MailProvider>,
    refusal: &Refusal,
    shows_answer: bool,
    on_details: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    let guide = provider.and_then(|it| it.guide);
    let checks = guide.map_or(&USUAL_CHECKS[..], |guide| guide.checks);
    let checks = (1..).zip(checks).map(|(number, key)| {
        div()
            .flex()
            .gap(dp(8.))
            .child(
                div()
                    .w(dp(14.))
                    .flex_none()
                    .text_color(palette.muted)
                    .child(format!("{number}.")),
            )
            .child(div().flex_1().min_w_0().child(t!(*key).into_owned()))
    });
    let id = id.into();
    let part = |name: &'static str| ElementId::NamedChild(id.clone().into(), name.into());
    let help = guide.map(|guide| {
        let page = guide.help;
        TextLink::new(part("help"), t!("account.help_page"), move |_, _, cx| {
            open_page(page, cx);
        })
    });
    let answer = refusal.answer.clone().filter(|it| !it.trim().is_empty());
    let details = answer
        .is_some()
        .then(|| TextLink::new(part("details"), t!("account.details"), on_details));
    div()
        .flex()
        .flex_col()
        .gap(dp(4.))
        .type_body()
        .child(div().child(t!("account.what_to_check").into_owned()))
        .children(checks)
        .child(
            div()
                .pt(dp(4.))
                .flex()
                .gap(dp(16.))
                .children(help)
                .children(details),
        )
        .children(answer.filter(|_| shows_answer).map(|words| {
            div()
                .type_note()
                .text_color(palette.muted)
                .child(t!("account.server_said", words = words).into_owned())
        }))
}
