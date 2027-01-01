//! The switches of the journal, and the sum of what arrived.

use gpui::{AnyElement, Context, Entity, Window, div, prelude::*};
use letter_core::Place;
use rust_i18n::t;

use super::JournalPage;
use crate::{
    journal::entry::{By, Period},
    shared::{
        palette::Palette,
        plural::plural,
        ui::{
            Button, IconName, Menu, MenuClosed, MenuEntry, Segmented, TypeScale, Working, dp, icon,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    By,
    Account,
}

/// The open menu of a filter.
pub(super) struct FilterMenu {
    of: Filter,
    menu: Entity<Menu>,
}

impl JournalPage {
    pub(super) fn filters(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let session = self.session.read(cx);
        let state = session.journal();
        let period = state.map_or(Period::Today, |state| state.period);
        let selected = Period::ALL.into_iter().position(|it| it == period);
        let options = Period::ALL.map(|period| t!(period_key(period)).into_owned().into());
        let changing = self.session.clone();
        let periods = Segmented::new(
            "journal-period",
            options.to_vec(),
            selected.unwrap_or_default(),
            move |index, _, cx| {
                changing.update(cx, |session, cx| {
                    session.ask_journal(|state| state.period = Period::ALL[index], cx);
                });
            },
        );
        let by = state.and_then(|state| state.by);
        let account = state.and_then(|state| state.account.as_ref());
        let account = account.and_then(|id| session.account(id));
        let account = account.map_or_else(|| t!("tree.all").into_owned(), |it| it.address.clone());
        // The old lines stay until the new ones are here.
        let is_coming = state.is_some_and(|it| it.is_reading && it.journal.is_some());
        let sign = Working::new("journal-coming", t!("journal.reading")).silent_words();
        let mut filters = vec![
            sign.in_place_of(is_coming, div().size(dp(16.)))
                .into_any_element(),
            periods.into_any_element(),
            self.filter(Filter::By, t!(by_key(by)).into_owned(), cx),
        ];
        if session.accounts.len() > 1 {
            filters.push(self.filter(Filter::Account, account, cx));
        }
        filters
    }

    fn filter(&self, filter: Filter, label: String, cx: &Context<Self>) -> AnyElement {
        let id = match filter {
            Filter::By => "journal-by",
            Filter::Account => "journal-account",
        };
        let open = self.menu.as_ref().filter(|open| open.of == filter);
        div()
            .relative()
            .flex_none()
            .child(
                Button::new(id, label)
                    .icon(IconName::ChevronDown)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_filter(filter, window, cx);
                    })),
            )
            .children(open.map(|open| open.menu.clone()))
            .into_any_element()
    }

    fn open_filter(&mut self, filter: Filter, window: &mut Window, cx: &mut Context<Self>) {
        let entries = match filter {
            Filter::By => self.who(),
            Filter::Account => self.accounts(cx),
        };
        let menu = Menu::open(entries, window, cx);
        cx.subscribe(&menu, |this, _, _: &MenuClosed, cx| {
            this.menu = None;
            cx.notify();
        })
        .detach();
        self.menu = Some(FilterMenu { of: filter, menu });
        cx.notify();
    }

    fn who(&self) -> Vec<MenuEntry> {
        let choices = [None].into_iter().chain(By::ALL.map(Some));
        let entries = choices.map(|by| {
            let session = self.session.clone();
            let symbol = match by {
                None => IconName::List,
                Some(By::You) => IconName::Users,
                Some(By::Letter) => IconName::Mail,
                Some(By::Programs) => IconName::Link,
            };
            MenuEntry::new(symbol, t!(by_key(by)), move |_, cx| {
                session.update(cx, |session, cx| {
                    session.ask_journal(|state| state.by = by, cx);
                });
            })
        });
        entries.collect()
    }

    fn accounts(&self, cx: &Context<Self>) -> Vec<MenuEntry> {
        let accounts = self.session.read(cx).accounts.iter();
        let accounts = accounts.map(|it| (it.address.clone(), Some(it.id.clone())));
        let all = (t!("tree.all").into_owned(), None);
        let entries = [all].into_iter().chain(accounts).map(|(name, account)| {
            let session = self.session.clone();
            MenuEntry::new(IconName::Mail, name, move |_, cx| {
                let account = account.clone();
                session.update(cx, |session, cx| {
                    session.ask_journal(|state| state.account = account, cx);
                });
            })
        });
        entries.collect()
    }

    /// `214 received = 4 need me + 3 unclear + 163 quiet. It adds up.`
    pub(super) fn sum(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let state = session.journal()?;
        let sum = &state.journal.as_ref()?.sum;
        let missing = session.attention.balance.missing();
        let parts = sum.places.iter();
        let parts = parts.map(|(place, count)| plural(place_key(*place), *count));
        let parts = parts.collect::<Vec<_>>().join(" + ");
        let received = plural("journal.received", sum.received);
        let words = if parts.is_empty() {
            received
        } else {
            format!("{received} = {parts}")
        };
        let (symbol, color, verdict) = if missing == 0 {
            let words = t!("journal.adds_up").into_owned();
            (IconName::Check, palette.muted, words)
        } else {
            let words = plural("journal.missing", missing);
            (IconName::Alert, palette.signal, words)
        };
        Some(
            div()
                .px(dp(24.))
                .py(dp(10.))
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap_x(dp(12.))
                .gap_y(dp(4.))
                .border_b_1()
                .border_color(palette.border)
                .child(div().min_w_0().child(words))
                .when(sum.received > 0 || missing > 0, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(6.))
                            .type_note()
                            .text_color(color)
                            .child(icon(symbol, dp(14.), color))
                            .child(verdict),
                    )
                })
                .into_any_element(),
        )
    }
}

fn period_key(period: Period) -> &'static str {
    match period {
        Period::Today => "journal.period.today",
        Period::Week => "journal.period.week",
        Period::Month => "journal.period.month",
        Period::Year => "journal.period.year",
    }
}

fn by_key(by: Option<By>) -> &'static str {
    match by {
        None => "journal.by.all",
        Some(By::You) => "journal.by.you",
        Some(By::Letter) => "journal.by.letter",
        Some(By::Programs) => "journal.by.programs",
    }
}

fn place_key(place: Place) -> &'static str {
    match place {
        Place::NeedsMe => "journal.place.needs_me",
        Place::Unclear => "journal.place.unclear",
        Place::Later => "journal.place.later",
        Place::Quiet => "journal.place.quiet",
        Place::Spam => "journal.place.spam",
        Place::Ordinary => "journal.place.ordinary",
    }
}
