//! The page: groups above, and exactly the mails of one of them below.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Div, Entity, ScrollStrategy, Task, UniformListScrollHandle, Window,
    div, prelude::*, uniform_list,
};
use letter_mail::MessageSummary;
use rust_i18n::t;

use super::{
    row::{HEAD, Widths, cell, newsletter_row, notice_row},
    state::{Group, GroupsState, Tab},
};
use crate::{
    app::{
        groups::{Groups, Standing},
        triage::{Fault, WINDOW},
    },
    attention::{TextLink, quiet_preview::About},
    session::{Page, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Chip, IconName, SmoothScroll, TypeScale, dp, empty_state, page_head},
    },
};

pub struct GroupsPage {
    pub(super) session: Entity<Session>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
    pub(super) mails_scroll: UniformListScrollHandle,
    pub(super) mails_smooth: SmoothScroll,
    /// The group whose mails are shown, and those mails.
    pub(super) group: Option<Group>,
    pub(super) mails: Option<Arc<Vec<MessageSummary>>>,
    loading: Option<Task<()>>,
    /// The reading that the mails belong to.
    read: Option<Arc<Groups>>,
    position: Option<(Tab, usize)>,
}

impl GroupsPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let (rows, mails) = (
            UniformListScrollHandle::new(),
            UniformListScrollHandle::new(),
        );
        let mut page = Self {
            smooth: SmoothScroll::uniform(&rows),
            scroll: rows,
            mails_smooth: SmoothScroll::uniform(&mails),
            mails_scroll: mails,
            group: None,
            mails: None,
            loading: None,
            read: None,
            position: None,
            session: session.clone(),
        };
        page.follow_session(session, cx);
        page
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let state = session.read(cx);
        if state.ground != Page::Area(super::GROUPS) {
            return;
        }
        let Some(groups) = state.area::<GroupsState>() else {
            return;
        };
        let position = groups.position().map(|at| (groups.tab, at));
        let group = groups.current();
        let read = groups.groups.clone();
        if position != self.position {
            if let Some((_, index)) = position {
                self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            }
            self.position = position;
        }
        // The mails may stand elsewhere now, though the group is the same.
        let is_new = match (&read, &self.read) {
            (Some(new), Some(old)) => !Arc::ptr_eq(new, old),
            (new, old) => new.is_some() != old.is_some(),
        };
        self.read = read;
        if group != self.group || is_new {
            let is_same = match (&group, &self.group) {
                (Some(Group::Notices(new)), Some(Group::Notices(old))) => new.mails == old.mails,
                (Some(new), Some(old)) => new.newest() == old.newest(),
                _ => false,
            };
            self.group = group;
            if !is_same {
                self.mails_scroll.scroll_to_item(0, ScrollStrategy::Top);
                self.mails = None;
            }
            self.load(cx);
        }
        cx.notify();
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(group) = self.group.clone() else {
            return;
        };
        let reader = self.session.read(cx).group_reader();
        let reading = cx.background_spawn(async move {
            Ok::<_, Fault>(match group {
                Group::Notices(group) => reader.mails(&group)?,
                Group::Newsletter(group) => reader.issues(&group, chrono::Utc::now() - WINDOW)?,
            })
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let mails = reading.await;
            this.update(cx, |this, cx| {
                match mails {
                    Ok(mails) => this.mails = Some(Arc::new(mails)),
                    Err(error) => this.session.update(cx, |session, _| session.report(error)),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn head(&self, state: &GroupsState, cx: &Context<Self>) -> Div {
        let chips = [
            (Tab::Notices, "thing.notices", IconName::Infrastructure),
            (Tab::Newsletters, "thing.newsletters", IconName::Newspaper),
        ];
        let chips = chips.map(|(tab, name, symbol)| {
            Chip::new(
                name,
                capitalised(&t!(name)),
                state.tab == tab,
                cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.show_groups(Some(tab), cx));
                }),
            )
            .icon(symbol)
            .count(state.count(tab) as u64)
        });
        page_head(t!("groups.place").into_owned(), cx).children(chips)
    }

    /// "Newsletters are quiet" is offered with its own preview, never switched
    /// on by itself.
    fn offer(&self, groups: &Groups, cx: &Context<Self>) -> Div {
        let row = div()
            .min_h(dp(40.))
            .px(dp(24.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(16.))
            .border_b_1()
            .border_color(Palette::of(cx).border);
        let words = |words: String| div().flex_1().min_w_0().truncate().child(words);
        match &groups.is_every_newsletter_quiet {
            Standing::Quiet(agreement) => {
                let date = DateLabel::new(agreement.at).day();
                let agreement = agreement.clone();
                let stop = cx.listener(move |this, _, _, cx| {
                    let agreement = agreement.clone();
                    this.session.update(cx, |session, cx| {
                        let words = t!("quiet.bar.stopped").into_owned();
                        session.stop_quiet(agreement, words, cx);
                    });
                });
                row.child(words(t!("groups.all_quiet", date = date).into_owned()))
                    .child(TextLink::new("all-stop", t!("quiet.stop"), stop))
            }
            _ => {
                let ask = cx.listener(|this, _, _, cx| {
                    this.session.update(cx, |session, cx| {
                        session.ask_quiet(About::EveryNewsletter, cx);
                    });
                });
                row.text_color(Palette::of(cx).muted)
                    .child(words(t!("groups.all_visible").into_owned()))
                    .child(TextLink::new("all-quiet", t!("groups.preview_all"), ask))
            }
        }
    }

    fn columns(tab: Tab, is_cramped: bool, cx: &App) -> Div {
        let widths = Widths::of(is_cramped);
        let name = |key: &str| t!(key).into_owned();
        let title = |key: &str| div().flex_1().min_w_0().child(name(key));
        let row = div()
            .h(dp(HEAD))
            .px(dp(12.))
            .flex()
            .flex_none()
            .items_center()
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(cell(widths.mark));
        let row = match tab {
            Tab::Notices => row
                .child(cell(widths.who).child(name("groups.column.who")))
                .child(title("groups.column.about"))
                .child(cell(widths.state).child(name("groups.column.state")))
                .child(cell(widths.count).child(name("groups.column.week")))
                .children(
                    widths
                        .bars
                        .map(|width| cell(width).child(name("groups.column.days"))),
                ),
            Tab::Newsletters => row
                .child(title("groups.column.newsletter"))
                .child(cell(widths.often).child(name("groups.column.often")))
                .child(cell(widths.opened).child(name("groups.column.read"))),
        };
        row.child(cell(widths.decision).child(name("groups.column.decision")))
    }

    fn rows(&self, groups: &Arc<Groups>, tab: Tab, at: Option<usize>, count: usize) -> Div {
        let (groups, session) = (groups.clone(), self.session.clone());
        let rows = uniform_list("groups", count, move |range, window, cx| {
            range
                .map(|index| {
                    let is_current = at == Some(index);
                    match tab {
                        Tab::Notices => {
                            let group = &groups.notices[index];
                            notice_row(&session, index, group, is_current, window, cx)
                        }
                        Tab::Newsletters => {
                            let group = &groups.newsletters[index];
                            newsletter_row(&session, index, group, is_current, window, cx)
                        }
                    }
                })
                .collect::<Vec<_>>()
        });
        let rows = rows.track_scroll(&self.scroll).size_full();
        div().flex_1().min_h_0().child(self.smooth.wrap(rows))
    }

    fn content(&self, state: &GroupsState, cx: &mut Context<Self>) -> AnyElement {
        let Some(groups) = &state.groups else {
            let (symbol, words) = match &state.fault {
                Some(reason) => (IconName::Alert, t!("groups.failed", reason = reason)),
                None => (IconName::Hourglass, t!("groups.reading")),
            };
            return empty_state(symbol, words.into_owned(), cx).into_any_element();
        };
        let (tab, count) = (state.tab, state.count(state.tab));
        let is_cramped = self.session.read(cx).is_cramped;
        // Without a newsletter there is nothing to try it on.
        let has_offer = count > 0 || groups.is_every_newsletter_quiet != Standing::Undecided;
        let offer = (tab == Tab::Newsletters && has_offer).then(|| self.offer(groups, cx));
        let page = div().size_full().flex().flex_col().children(offer);
        if count == 0 {
            let nothing = empty_state(IconName::Layers, t!("groups.nothing").into_owned(), cx);
            return page.child(nothing.flex_1()).into_any_element();
        }
        page.child(Self::columns(tab, is_cramped, cx))
            .child(self.rows(groups, tab, state.position(), count))
            .children(self.detail(cx))
            .into_any_element()
    }
}

fn capitalised(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

impl Render for GroupsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.clone();
        let none = GroupsState::default();
        let page = div().size_full().flex().flex_col().type_body();
        let (head, content) = {
            let state = session
                .read(cx)
                .area::<GroupsState>()
                .map(GroupsState::shown);
            let state = state.unwrap_or(none);
            (self.head(&state, cx), self.content(&state, cx))
        };
        page.child(head)
            .child(div().flex_1().min_h_0().child(content))
    }
}
