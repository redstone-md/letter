//! The pages about old mail, alerts and the background.

use gpui::{Context, Div, Stateful, div, prelude::*};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::{
    Welcome,
    answers::{list, sample},
    choices::{From, can_start_itself},
    frame::{Page, heading},
};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{Button, Tick, Toggle, dp},
    },
};

impl Welcome {
    pub(super) fn start(&self, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let count = session.unread_mail();
        let is_reading = session.is_reading_old_mail() || !session.health.is_everything_read();
        let hint = match (count, is_reading) {
            _ if !session.has_connected() => t!("welcome.start.hint_waiting"),
            (0, _) => t!("welcome.start.hint_none"),
            (count, true) => t!("welcome.start.hint", count = grouped(count)),
            (count, false) => t!("welcome.start.hint_all", count = grouped(count)),
        };
        let answers = [
            (From::Today, "today"),
            (From::Day, "date"),
            (From::Always, "all"),
        ];
        let is_wrong = self.choices.from == From::Day && !self.choices.is_complete(cx);
        let answers = answers.into_iter().enumerate().map(|(index, (from, key))| {
            let is_chosen = self.choices.from == from;
            let words = [
                t!(format!("welcome.start.{key}")).into_owned(),
                t!(format!("welcome.start.{key}_more")).into_owned(),
            ];
            let day = (from == From::Day && is_chosen).then(|| {
                div()
                    .id("day-box")
                    .w(dp(132.))
                    .flex_none()
                    // The field has the click for itself.
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(self.choices.day.clone())
            });
            self.option(index, words, is_chosen, cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choices.from = from;
                    cx.notify();
                }))
                .children(day)
        });
        let note = |words: String, color| div().mt(dp(16.)).text_color(color).child(words);
        let content = div()
            .child(heading(
                self.title(SetupStep::Start, cx),
                Some(hint.into_owned()),
                cx,
            ))
            .child(list(answers))
            .child(if is_wrong {
                note(t!("first_look.setting_wrong").into_owned(), palette.signal)
            } else {
                note(t!("welcome.start.undo").into_owned(), palette.muted)
            });
        self.step_page(content, !is_wrong, SetupStep::Start, cx)
    }

    pub(super) fn alerts(&self, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let hides = self.choices.hides_content;
        let answers = [(true, "hide"), (false, "full")];
        let answers = answers
            .into_iter()
            .enumerate()
            .map(|(index, (hidden, key))| {
                let words = [
                    t!(format!("welcome.alerts.{key}")).into_owned(),
                    t!(format!("welcome.alerts.{key}_more")).into_owned(),
                ];
                self.option(index, words, hides == hidden, cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choices.hides_content = hidden;
                        cx.notify();
                    }))
                    .child(sample(hidden, cx))
            });
        let hours = self.session.read(cx).settings.notifications.quiet_hours;
        let quiet = t!("welcome.alerts.quiet", from = hours.from, to = hours.to).into_owned();
        let toggle = {
            let change = cx.listener(|this: &mut Self, on: &bool, _, cx| {
                this.choices.is_quiet = *on;
                cx.notify();
            });
            Toggle::new(
                "quiet",
                quiet.clone(),
                self.choices.is_quiet,
                move |on, window, cx| {
                    change(&on, window, cx);
                },
            )
        };
        let quiet = div()
            .mt(dp(20.))
            .flex()
            .items_center()
            .gap(dp(14.))
            .child(
                div().flex_1().min_w_0().child(quiet).child(
                    div()
                        .text_color(palette.muted)
                        .child(t!("welcome.alerts.quiet_more").into_owned()),
                ),
            )
            .child(toggle);
        // The example ends with its window and tells the desktop nothing.
        let can_try = self.session.read(cx).presence.wishes.is_some();
        let content = div()
            .child(heading(
                self.title(SetupStep::Alerts, cx),
                Some(t!("welcome.alerts.hint").into_owned()),
                cx,
            ))
            .child(list(answers))
            .child(quiet)
            .children(can_try.then(|| self.test_row(cx)));
        self.step_page(content, true, SetupStep::Alerts, cx)
    }

    /// "Show an example", and whether it arrived.
    fn test_row(&self, cx: &Context<Self>) -> Div {
        let show = Button::new("show-alert", t!("welcome.alerts.test")).on_click(cx.listener(
            |this, _, _, cx| {
                this.choices.asks_about_alert = true;
                this.session.update(cx, Session::test_alert);
                cx.notify();
            },
        ));
        let heard = |is_heard: bool| {
            cx.listener(move |this: &mut Self, _, _, cx| {
                this.choices.asks_about_alert = false;
                this.session.update(cx, |session, cx| {
                    if !is_heard {
                        // The help is a page of the program. The question comes
                        // back with "The setup is not finished".
                        session.leave_opening(cx);
                    }
                    session.confirm_alerts(is_heard, cx);
                });
                cx.notify();
            })
        };
        div()
            .mt(dp(20.))
            .pt(dp(20.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(12.))
            .border_t_1()
            .border_color(Palette::of(cx).border)
            .child(show)
            .when(self.choices.asks_about_alert, |row| {
                row.child(div().flex_1().child(t!("welcome.alerts.seen").into_owned()))
                    .child(Button::new("seen", t!("welcome.alerts.yes")).on_click(heard(true)))
                    .child(
                        Button::new("not-seen", t!("welcome.alerts.no"))
                            .quiet()
                            .on_click(heard(false)),
                    )
            })
    }

    pub(super) fn watch(&self, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let keeps = self.choices.keeps_watching;
        // Some desktops there show no icons beside the clock.
        let more = if cfg!(target_os = "linux") {
            t!("welcome.watch.yes_unseen")
        } else {
            t!("welcome.watch.yes_more")
        };
        let answers = [
            (true, t!("welcome.watch.yes"), more),
            (false, t!("welcome.watch.no"), t!("welcome.watch.no_more")),
        ];
        let can_start = can_start_itself(self.session.read(cx));
        let answers = answers
            .into_iter()
            .enumerate()
            .map(|(index, (on, title, more))| {
                let words = [title.into_owned(), more.into_owned()];
                let choose = cx.listener(move |this: &mut Self, _, _, cx| {
                    this.choices.keeps_watching = on;
                    cx.notify();
                });
                let option = self.option(index, words, keeps == on, cx).on_click(choose);
                if !(on && keeps && can_start) {
                    return option;
                }
                // Below the answer it belongs to, and inside of its frame.
                option
                    .flex_wrap()
                    .child(self.start_with_computer(cx).ml(dp(32.)))
            });
        let content = div()
            .child(heading(
                self.title(SetupStep::Watch, cx),
                Some(t!("welcome.watch.hint").into_owned()),
                cx,
            ))
            .child(list(answers))
            .text_color(palette.text);
        self.step_page(content, true, SetupStep::Watch, cx)
    }

    fn start_with_computer(&self, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let words = t!("welcome.watch.login").into_owned();
        let is_on = self.choices.starts_with_computer;
        let flip = |this: &mut Self, cx: &mut Context<Self>| {
            this.choices.starts_with_computer = !this.choices.starts_with_computer;
            cx.notify();
        };
        let tick = Tick::new(
            "with-computer",
            words.clone(),
            is_on,
            cx.listener(move |this, _: &bool, _, cx| {
                cx.stop_propagation();
                flip(this, cx);
            }),
        );
        div()
            .id("with-computer-row")
            .w_full()
            .pt(dp(12.))
            .flex()
            .items_center()
            .gap(dp(10.))
            .border_t_1()
            .border_color(palette.border)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                flip(this, cx);
            }))
            .child(tick)
            .child(div().child(format!("{words}.")))
            .child(
                div()
                    .text_color(palette.muted)
                    .child(t!("welcome.watch.login_more").into_owned()),
            )
    }
}
