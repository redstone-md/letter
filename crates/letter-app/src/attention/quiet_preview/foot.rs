//! The question above the preview, the answers below it, and what stands there
//! when nothing can be asked.

use chrono::Utc;
use gpui::{Context, Div, div, prelude::*};
use letter_attention::Target;
use rust_i18n::t;

use super::{
    sheet::{QuietSheet, Stage},
    state::About,
};
use crate::{
    app::triage::{Agreement, Consent},
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{Button, IconName, TypeScale, dp, empty_state, waiting_state},
    },
};

impl QuietSheet {
    pub(super) fn title(&self) -> String {
        let key = match &self.stage {
            Stage::Agreed(_) => "quiet.title.agreed",
            Stage::Choosing(choice) if choice.is_rare() => {
                return plural("quiet.title.rare", choice.quiet() as u64);
            }
            Stage::Choosing(choice) if !choice.is_for_meant() => "quiet.title.impossible",
            Stage::Choosing(choice) => match &choice.rehearsal.consent {
                Consent::Newsletter(target) if *target == Target::every_newsletter() => {
                    "quiet.title.every_newsletter"
                }
                Consent::Newsletter(_) => "quiet.title.newsletter",
                Consent::Texts(..) => "quiet.title.like_this",
            },
            _ if self.about == Some(About::EveryNewsletter) => "quiet.title.every_newsletter",
            Stage::Reading(Some(glance)) if glance.is_newsletter => "quiet.title.newsletter",
            // Until it is known what kind of mail this is, no kind is named.
            Stage::Reading(None) => "quiet.title.reading",
            _ => "quiet.title.like_this",
        };
        t!(key).into_owned()
    }

    pub(super) fn head(&self, cx: &Context<Self>) -> Div {
        let reach = match &self.stage {
            Stage::Reading(Some(glance)) => Some(glance.who.clone()),
            Stage::Choosing(choice) => {
                let time = match choice.rehearsal.read_since {
                    None => t!("quiet.last_90_days").into_owned(),
                    Some(since) => {
                        let days = (Utc::now() - since).num_days().max(1);
                        plural("quiet.based_on", days.unsigned_abs())
                    }
                };
                let who = &choice.rehearsal.who;
                Some(if who.is_empty() {
                    time
                } else {
                    format!("{who}, {time}")
                })
            }
            _ => None,
        };
        div()
            .h(dp(56.))
            .px(dp(24.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(16.))
            .child(div().flex_none().type_heading().child(self.title()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_color(Palette::of(cx).muted)
                    .children(reach),
            )
    }

    /// Everything but the choice itself.
    pub(super) fn message(&self, cx: &Context<Self>) -> Div {
        let (symbol, words) = match &self.stage {
            Stage::Reading(_) => {
                return waiting_state("quiet-reading", t!("quiet.reading").into_owned());
            }
            Stage::Failed(reason) => {
                let words = t!("quiet.failed", reason = reason);
                (IconName::Alert, words.into_owned())
            }
            Stage::Gone => (IconName::Mail, t!("quiet.gone").into_owned()),
            Stage::Agreed(agreement) => (IconName::Bell, agreed_words(agreement)),
            Stage::Choosing(_) => return div(),
        };
        empty_state(symbol, words, cx)
    }

    pub(super) fn foot(&self, cx: &Context<Self>) -> Div {
        let row = div()
            .min_h(dp(56.))
            .px(dp(24.))
            .py(dp(12.))
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(dp(8.))
            .child(
                div()
                    .flex_1()
                    .whitespace_nowrap()
                    .text_color(Palette::of(cx).muted)
                    .child(t!("quiet.server").into_owned()),
            );
        let is_choice = matches!(&self.stage, Stage::Choosing(choice) if choice.is_possible());
        let label = if is_choice || matches!(self.stage, Stage::Reading(_)) {
            t!("quiet.cancel")
        } else {
            t!("quiet.close")
        };
        let cancel = Button::new("quiet-cancel", label.into_owned())
            .key("Esc")
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)));
        let row = row.child(cancel);
        match &self.stage {
            Stage::Agreed(agreement) => {
                let agreement = agreement.clone();
                row.child(
                    Button::new("quiet-stop", t!("quiet.stop").into_owned())
                        .icon(IconName::Eye)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.about.is_none() {
                                return;
                            }
                            let agreement = agreement.clone();
                            this.close(cx);
                            this.session.update(cx, |session, cx| {
                                let words = t!("quiet.bar.stopped").into_owned();
                                session.stop_quiet(agreement, words, cx);
                            });
                        })),
                )
            }
            Stage::Choosing(choice) if is_choice => {
                let words = if !self.trying.is_empty() {
                    t!("quiet.counting").into_owned()
                } else if choice.is_empty() {
                    t!("quiet.tick_first").into_owned()
                } else {
                    let (quiet, kept) = (choice.quiet() as u64, choice.visible() as u64);
                    if kept == 0 {
                        t!("quiet.agree_all", quiet = grouped(quiet)).into_owned()
                    } else {
                        let (quiet, kept) = (grouped(quiet), grouped(kept));
                        t!("quiet.agree", quiet = quiet, kept = kept).into_owned()
                    }
                };
                let can_agree = self.can_agree();
                let trial = choice.has_ticks().then(|| {
                    Button::new("quiet-try", t!("quiet.only_try").into_owned())
                        .disabled(!can_agree)
                        .on_click(cx.listener(|this, _, _, cx| this.agree(true, cx)))
                });
                row.children(trial).child(
                    Button::new("quiet-agree", words)
                        .key("Enter")
                        .primary()
                        .disabled(!can_agree)
                        .on_click(cx.listener(|this, _, _, cx| this.agree(false, cx))),
                )
            }
            _ => row,
        }
    }
}

fn agreed_words(agreement: &Agreement) -> String {
    let date = DateLabel::new(agreement.at).day();
    let key = match &agreement.consent {
        Consent::Newsletter(target) if *target == Target::every_newsletter() => {
            "quiet.agreed.every_newsletter"
        }
        Consent::Newsletter(_) => "quiet.agreed.newsletter",
        Consent::Texts(..) => "quiet.agreed.like_this",
    };
    t!(key, date = date).into_owned()
}
