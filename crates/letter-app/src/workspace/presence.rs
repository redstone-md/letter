//! What the window says and asks about its own end and about alerts.

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use rust_i18n::t;

use super::Workspace;
use crate::{
    session::{Page, Session, presence::PresenceLine},
    shared::{
        palette::Palette,
        plural::plural,
        ui::{Button, FaultLine, IconName, TypeScale, dp, float_shadow, icon},
    },
    welcome::{
        place_of, step_name,
        tour::{Target, target},
    },
};

impl Workspace {
    /// One line at the lower edge of Now. That alerts do not work is said in the
    /// mail as well.
    pub(super) fn presence_line(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let line = session.presence_line()?;
        let is_fault = matches!(line, PresenceLine::AlertsFail(_));
        let is_left = matches!(line, PresenceLine::Unfinished(_));
        let is_here = session.page == Page::Now && (is_left || session.first_look().is_none())
            || is_fault && session.page == Page::Mail;
        if !is_here || session.mail.is_reading {
            return None;
        }
        Some(match line {
            PresenceLine::AlertsFail(fault) => div()
                .px(dp(12.))
                .py(dp(8.))
                .flex_none()
                .child(
                    FaultLine::new(fault.words()).action(
                        Button::new("test-alert", t!("presence.test"))
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update(cx, Session::test_alert);
                            })),
                    ),
                )
                .into_any_element(),
            PresenceLine::Unfinished(step) => {
                let place = format!("{}: {}", place_of(session, step), step_name(step));
                let words = format!("{}. {place}", t!("welcome.unfinished.title"));
                question(
                    words,
                    session.shows_first_look(),
                    [t!("welcome.unfinished.go"), t!("welcome.setup.later")],
                    |session, goes_on, cx| {
                        if goes_on {
                            session.go_on_with_setup(cx);
                        } else {
                            session.end_setup(cx);
                        }
                    },
                    cx,
                )
            }
            PresenceLine::TakeTour => question(
                t!("welcome.tour.offer").into_owned(),
                false,
                [t!("presence.yes"), t!("presence.no")],
                |session, is_wanted, cx| {
                    if is_wanted {
                        session.start_example(cx);
                    }
                    session.note_tour(cx);
                },
                cx,
            ),
            PresenceLine::WasItHeard => question(
                t!("presence.heard").into_owned(),
                false,
                [t!("presence.yes"), t!("presence.no_help")],
                Session::confirm_alerts,
                cx,
            ),
            PresenceLine::KeepWatching => question(
                t!("presence.keep_watching").into_owned(),
                false,
                [t!("presence.yes"), t!("presence.no")],
                Session::answer_keep_watching,
                cx,
            ),
            PresenceLine::AskForUpdates => question(
                t!(
                    "updates.question",
                    host = session.update_host().unwrap_or_default()
                )
                .into_owned(),
                false,
                [t!("presence.yes"), t!("presence.no")],
                Session::set_daily_updates,
                cx,
            ),
        })
    }

    /// The question that comes with the first closing (section 12).
    pub(super) fn closing_question(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.session.read(cx).presence.is_closing {
            return None;
        }
        let answer = |on: bool| {
            cx.listener(move |this: &mut Self, _, window: &mut Window, cx| {
                this.session.update(cx, |session, cx| {
                    session.answer_keep_watching(on, cx);
                    session.close_window(window, cx);
                });
            })
        };
        let buttons = [
            Button::new("stop-watching", t!("presence.no")).on_click(answer(false)),
            Button::new("keep-watching", t!("presence.yes"))
                .primary()
                .on_click(answer(true)),
        ];
        Some(closing_sheet(
            Closing {
                name: t!("presence.closing_title").into_owned(),
                title: t!("presence.keep_watching").into_owned(),
                body: vec![t!("presence.closing_hint").into_owned()],
            },
            buttons,
            Session::stay_open,
            cx,
        ))
    }

    /// Letters that no disk took would end with Letter.
    pub(super) fn losing_question(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let ending = &self.session.read(cx).writing.ending;
        if ending.asks_about.is_empty() || ending.is_let_go {
            return None;
        }
        let act = |act: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(move |this: &mut Self, _, _: &mut Window, cx| this.update(cx, act))
        };
        let buttons = [
            Button::new("lose-letters", t!("outbox.ending.lose"))
                .on_click(act(Session::end_without_letters)),
            Button::new("copy-letters", t!("outbox.ending.copy"))
                .on_click(act(Session::copy_unsaved)),
            Button::new("keep-letters", t!("outbox.ending.stay"))
                .primary()
                .on_click(act(Session::stay_with_letters)),
        ];
        let subjects = ending.subjects().take(NAMED_LETTERS);
        let mut body: Vec<_> = subjects.map(|subject| format!("“{subject}”")).collect();
        let hidden = ending.asks_about.len().saturating_sub(NAMED_LETTERS);
        if hidden > 0 {
            body.push(plural("bulk.more_mails", hidden as u64));
        }
        body.push(t!("outbox.ending.hint").into_owned());
        let title = plural("outbox.ending.title", ending.asks_about.len() as u64);
        let closing = Closing {
            name: title.clone(),
            title,
            body,
        };
        Some(closing_sheet(
            closing,
            buttons,
            Session::stay_with_letters,
            cx,
        ))
    }
}

/// So many letters are named before the others are counted.
const NAMED_LETTERS: usize = 4;

/// What stands on a sheet that comes before the end.
struct Closing {
    /// For screen readers.
    name: String,
    title: String,
    body: Vec<String>,
}

/// A click beside it means `stay`.
fn closing_sheet<const BUTTONS: usize>(
    closing: Closing,
    buttons: [Button; BUTTONS],
    stay: fn(&mut Session, &mut Context<Session>),
    cx: &Context<Workspace>,
) -> AnyElement {
    let palette = Palette::of(cx);
    let line = |text: String| div().text_color(palette.muted).truncate().child(text);
    let (hint, lines) = closing.body.split_last().map_or_else(
        || (String::new(), Vec::new()),
        |(hint, lines)| (hint.clone(), lines.to_vec()),
    );
    let sheet = div()
        .id("closing-sheet")
        .role(gpui::Role::Dialog)
        .aria_label(closing.name)
        .occlude()
        .w(dp(460.))
        .max_w_full()
        .p(dp(24.))
        .flex()
        .flex_col()
        .gap(dp(12.))
        .rounded(px(12.))
        .bg(palette.surface)
        .shadow(float_shadow(palette))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(div().type_heading().child(closing.title))
        .children(lines.into_iter().map(line))
        .child(div().text_color(palette.muted).child(hint))
        .child(
            div()
                .pt(dp(8.))
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(dp(8.))
                .children(buttons),
        );
    div()
        .id("closing-scrim")
        .absolute()
        .inset_0()
        .occlude()
        .p(dp(24.))
        .flex()
        .items_center()
        .justify_center()
        .bg(palette.scrim)
        .on_click(cx.listener(move |this, _, _, cx| this.update(cx, stay)))
        .children(target(Target::Cover, cx))
        .child(sheet)
        .into_any_element()
}

fn question(
    text: String,
    is_on_desk: bool,
    [yes, no]: [impl Into<gpui::SharedString>; 2],
    answer: fn(&mut Session, bool, &mut Context<Session>),
    cx: &Context<Workspace>,
) -> AnyElement {
    let palette = Palette::of(cx);
    let ink = if is_on_desk {
        palette.desk_text
    } else {
        palette.ink
    };
    let button = |id: &'static str, label: gpui::SharedString, is_yes: bool| {
        Button::new(id, label)
            .small()
            .when(is_on_desk, Button::on_desk)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.update(cx, |session, cx| answer(session, is_yes, cx));
            }))
    };
    div()
        .min_h(dp(44.))
        .px(dp(16.))
        .py(dp(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(8.))
        .map(|it| {
            if is_on_desk {
                it.text_color(palette.desk_text)
            } else {
                it.border_t_1().border_color(palette.border)
            }
        })
        .child(icon(IconName::Info, dp(16.), ink))
        .child(div().flex_1().min_w_0().child(text))
        .child(button("answer-yes", yes.into(), true))
        .child(button("answer-no", no.into(), false))
        .into_any_element()
}
