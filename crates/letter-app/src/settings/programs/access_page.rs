use std::sync::Arc;

use chrono::{Days, Local};
use gpui::{
    AnyElement, App, Context, Entity, SharedString, UniformListScrollHandle, Window, div,
    prelude::*, uniform_list,
};
use letter_core::{AccessDay, AccessLog};
use rust_i18n::t;

use super::ACCESS_LOG;
use crate::{
    accounts::account_stamp,
    areas::Scrolled,
    session::{Page, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::plural,
        ui::{
            Button, FaultLine, IconButton, IconName, SmoothScroll, Tooltip, TypeScale, dp,
            empty_state, page_head,
        },
    },
};

/// So long the lines are kept.
const YEAR: Days = Days::new(365);
/// More stamps than this say nothing; the hint names all accounts.
const STAMPS: usize = 6;

enum State {
    Reading,
    Failed,
    Ready(Arc<Vec<AccessDay>>),
}

/// What connected programs have read.
pub struct AccessPage {
    session: Entity<Session>,
    state: State,
    is_shown: bool,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
}

impl AccessPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let scroll = UniformListScrollHandle::new();
        let page = Self {
            smooth: SmoothScroll::uniform(&scroll),
            scroll,
            session,
            state: State::Reading,
            is_shown: true,
        };
        page.read(cx);
        page
    }

    /// Programs write while the window is open, so every visit reads again.
    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let is_shown = session.read(cx).page == Page::Area(ACCESS_LOG);
        if is_shown && !self.is_shown {
            self.read(cx);
        }
        self.is_shown = is_shown;
        cx.notify();
    }

    fn read(&self, cx: &mut Context<Self>) {
        let work = self.session.read(cx).services.work.clone();
        let reading = cx.background_spawn(async move {
            let today = Local::now().date_naive();
            work.since(today.checked_sub_days(YEAR).unwrap_or(today))
        });
        cx.spawn(async move |this, cx| {
            let state = match reading.await {
                Ok(days) => State::Ready(Arc::new(days)),
                Err(error) => {
                    tracing::warn!(%error, "the access log was not read");
                    State::Failed
                }
            };
            this.update(cx, |this, cx| {
                this.state = state;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn rows(&self, days: &Arc<Vec<AccessDay>>, cx: &Context<Self>) -> AnyElement {
        if days.is_empty() {
            let words = t!("programs.log_empty").into_owned();
            return empty_state(IconName::History, words, cx).into_any_element();
        }
        let (session, days) = (self.session.clone(), days.clone());
        let lines = uniform_list("access-log", days.len(), move |range, _, cx| {
            range
                .map(|index| line(session.read(cx), index, &days[index], cx))
                .collect::<Vec<_>>()
        });
        let lines = lines.track_scroll(&self.scroll).size_full();
        self.smooth
            .wrap_faded(lines, Palette::of(cx).surface)
            .into_any_element()
    }

    fn failed(cx: &Context<Self>) -> AnyElement {
        let again = Button::new("read-again", t!("programs.again"))
            .small()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state = State::Reading;
                this.read(cx);
                cx.notify();
            }));
        let words = t!("programs.log_failed").into_owned();
        let line = FaultLine::new(words).action(again);
        div().p(dp(12.)).child(line).into_any_element()
    }
}

fn line(session: &Session, index: usize, entry: &AccessDay, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let used = &entry.total;
    let counts = [
        (used.searches > 0).then(|| plural("programs.searches", used.searches.into())),
        Some(plural("programs.mails", used.mails.into())),
    ];
    let counts = counts.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let known = used.accounts.iter().filter_map(|id| session.account(id));
    let mut names: Vec<_> = known.map(|account| account.name.clone()).collect();
    let gone = used.accounts.len() - names.len();
    if gone > 0 {
        names.push(plural("programs.gone", gone as u64));
    }
    let names = SharedString::from(names.join(", "));
    let stamps = used.accounts.iter().take(STAMPS);
    let stamps: Vec<_> = stamps
        .filter_map(|id| account_stamp(session, id, 22.))
        .collect();
    let day = DateLabel::whole_day(entry.day);
    let words = SharedString::from(format!("{day}, {}, {counts}, {names}", entry.program));
    let cell = || div().min_w_0().truncate();
    div()
        .id(("access", index))
        .role(gpui::Role::ListItem)
        .aria_label(words)
        .w_full()
        .h(dp(44.))
        .px(dp(12.))
        .flex()
        .items_center()
        .gap(dp(16.))
        .child(
            cell()
                .w(dp(136.))
                .flex_none()
                .text_color(palette.muted)
                .child(day),
        )
        .child(cell().flex_1().child(entry.program.clone()))
        .child(cell().w(dp(272.)).text_color(palette.muted).child(counts))
        .child(
            div()
                .id("accounts")
                .w(dp(176.))
                .flex_none()
                .flex()
                .items_center()
                .gap(dp(4.))
                .when(!names.is_empty(), |this| {
                    this.tooltip(Tooltip::of(names.clone(), None))
                })
                .children(stamps)
                .when(gone > 0, |this| {
                    let gone = plural("programs.gone", gone as u64);
                    this.child(cell().type_note().text_color(palette.muted).child(gone))
                }),
        )
        .into_any_element()
}

impl Scrolled for AccessPage {
    fn scrolled(&self) -> &SmoothScroll {
        &self.smooth
    }
}

impl Render for AccessPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.state {
            State::Ready(days) => self.rows(days, cx),
            State::Failed => Self::failed(cx),
            State::Reading => div()
                .p(dp(24.))
                .text_color(Palette::of(cx).muted)
                .child(t!("programs.log_reading").into_owned())
                .into_any_element(),
        };
        let back = IconButton::new("log-back", IconName::Back, t!("settings.title")).on_click(
            cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.show(Page::Settings, cx));
            }),
        );
        let again = IconButton::new("log-again", IconName::Refresh, t!("programs.again"))
            .on_click(cx.listener(|this, _, _, cx| this.read(cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(
                div()
                    .relative()
                    .child(page_head(t!("programs.log").into_owned(), cx).pl(dp(60.)))
                    .child(
                        div()
                            .absolute()
                            .left(dp(20.))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(back),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(dp(20.))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(again),
                    ),
            )
            .child(
                div()
                    .px(dp(24.))
                    .pt(dp(12.))
                    .type_note()
                    .text_color(Palette::of(cx).muted)
                    .child(t!("programs.log_note").into_owned()),
            )
            .child(div().flex_1().min_h_0().p(dp(12.)).child(body))
    }
}
