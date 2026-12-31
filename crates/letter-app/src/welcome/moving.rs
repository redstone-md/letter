//! Mailboxes on their way from another program, and what became of them.

use gpui::{App, Context, Div, Hsla, div, prelude::*, px, relative};
use letter_accounts::Account;
use letter_settings::SetupStep;
use rust_i18n::t;

use super::{
    MailPage, Welcome,
    frame::{Page, heading},
};
use crate::{
    accounts::{Found, ImportList, Move, service_name},
    shared::{
        palette::Palette,
        plural::{plural, plural_with},
        ui::{Button, IconName, Stamp, Tooltip, TypeScale, dp, icon},
    },
};

impl Welcome {
    /// Those that are brought over, in the order of the other program.
    fn moved<'a>(&self, cx: &'a App) -> Vec<Found<'a>> {
        let found = self.import.read(cx).found(cx).into_iter();
        found
            .filter(|it| it.is_chosen && it.state != Move::Known)
            .collect()
    }

    pub(super) fn is_moving(&self, cx: &App) -> bool {
        self.import.read(cx).is_reading_passwords()
            || self.moved(cx).iter().any(|it| !it.state.is_over())
    }

    pub(super) fn moving_title(&self, cx: &App) -> String {
        if self.is_moving(cx) {
            return t!("welcome.moving.title").into_owned();
        }
        let moved = self.moved(cx);
        let left = moved.iter().filter(|it| it.state.needs_user()).count();
        let total = moved.len();
        if left == 0 {
            return plural("welcome.moved.title_all", total as u64);
        }
        let here = (total - left) as u64;
        if here == 0 {
            return t!("welcome.moved.title_none").into_owned();
        }
        plural_with(
            "welcome.moved.title",
            here,
            &[("total", total.to_string().as_str())],
        )
    }

    pub(super) fn moving(&self, cx: &Context<Self>) -> Page {
        let palette = Palette::of(cx);
        let title = self.title(SetupStep::Mail, cx);
        let is_moving = self.is_moving(cx);
        let mut moved = self.moved(cx);
        let without = |state: Move| matches!(state, Move::NeedsPassword | Move::Refused);
        let lacking = moved.iter().filter(|it| without(it.state)).count() as u64;
        let left = moved.iter().filter(|it| it.state.needs_user()).count() as u64;
        let import = self.import.read(cx);
        let is_waiting = import.is_signing_in(cx);
        let to_ask = import.service_to_ask(cx).filter(|_| !is_moving);
        let is_back = self.session.read(cx).is_back_from_browser();
        let hint = if is_waiting && !is_back {
            t!("sign_in.waiting_hint").into_owned()
        } else if let Some(service) = to_ask {
            t!(
                "welcome.moved.hint_browser",
                service = service_name(service)
            )
            .into_owned()
        } else if self.import.read(cx).is_reading_passwords() {
            t!("welcome.moving.reading").into_owned()
        } else if is_moving {
            t!("welcome.moving.hint").into_owned()
        } else if lacking > 0 && lacking == left {
            plural("welcome.moved.hint", lacking)
        } else if left > 0 {
            t!("welcome.moved.hint_silent").into_owned()
        } else {
            t!("welcome.moved.hint_all").into_owned()
        };
        let over = moved.iter().filter(|it| it.state.is_over()).count();
        let share = over as f32 / moved.len().max(1) as f32;
        let bar = is_moving.then(|| progress(share, cx).mt(dp(20.)));
        if !is_moving {
            // What waits for the user must not stand below what is done.
            moved.sort_by_key(|it| !it.state.needs_user());
        }
        let rows = moved
            .iter()
            .enumerate()
            .map(|(index, mailbox)| self.moving_row(index, mailbox, cx));
        let content = div()
            .child(heading(title, Some(hint), cx))
            .children(bar)
            .children(is_waiting.then(|| self.waiting_row(cx)))
            .children(to_ask.map(|service| self.browser_row(service, cx)))
            .child(
                div()
                    .mt(dp(if is_moving { 12. } else { 20. }))
                    .border_t_1()
                    .border_color(palette.border)
                    .children(rows),
            );
        let content = content.children(self.left_behind(cx));
        let onward = t!("welcome.setup.next").into_owned();
        if is_moving {
            return Page::new(content).next(onward, false);
        }
        let page = Page::new(content);
        // Without a mailbox the next pages would ask about mail that is not
        // there.
        let page = if let Some(service) = to_ask.filter(|_| self.signs_in_first(cx)) {
            let words = t!("sign_in.with", service = service_name(service));
            page.out(onward, |this, _, cx| this.leave_mail(cx))
                .next(words.into_owned(), true)
        } else if self.first_step(cx).is_some() {
            page.out(onward, |this, _, cx| this.leave_mail(cx))
                .next(t!("welcome.moved.enter").into_owned(), true)
        } else {
            page.next(onward, true)
        };
        page.out(t!("welcome.joined.more").into_owned(), |this, _, cx| {
            this.show_page(MailPage::Where, cx);
        })
    }

    /// The next mailbox of the list that lacks its password.
    pub(super) fn next_open(&self, cx: &App) -> Option<Account> {
        let mut moved = self.moved(cx).into_iter();
        let is_open = |it: &Found| matches!(it.state, Move::NeedsPassword | Move::Refused);
        moved.find(is_open).map(|it| it.account.clone())
    }

    /// The same while nothing at all is connected.
    pub(super) fn first_step(&self, cx: &App) -> Option<Account> {
        let has_none = !self.session.read(cx).has_connected();
        self.next_open(cx).filter(|_| has_none)
    }

    /// The other mailboxes of the list, so that no two stamps look the same.
    pub(super) fn stamps_beside<'a>(
        &self,
        mailbox: &Found,
        cx: &'a App,
    ) -> Vec<&'a letter_accounts::Stamp> {
        let all = self.import.read(cx).found(cx).into_iter();
        all.filter(|other| other.account.id != mailbox.account.id)
            .map(|other| &other.account.stamp)
            .collect()
    }

    fn moving_row(&self, index: usize, mailbox: &Found, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let state = |words: String, color: Hsla| {
            div().flex_none().type_note().text_color(color).child(words)
        };
        let muted = palette.muted;
        let account = mailbox.account.clone();
        let enter = Button::new(("enter", index), t!("welcome.moved.enter"))
            .small()
            .on_click({
                let account = account.clone();
                cx.listener(move |this, _, _, cx| this.enter_password(&account, cx))
            });
        let session = self.session.read(cx);
        let is_back = session.is_back_from_browser();
        let cannot_send = session.cannot_send.get(&account.id).cloned();
        let is_moving = self.is_moving(cx);
        let row = div()
            .h(dp(40.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .border_b_1()
            .border_color(palette.border)
            .when(mailbox.state == Move::Queued, |row| row.text_color(muted))
            .child(Stamp::new(&mailbox.account.stamp, 22.).beside(&self.stamps_beside(mailbox, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(mailbox.account.address.clone()),
            );
        match mailbox.state {
            Move::Queued | Move::Open(_) => {
                row.child(state(t!("welcome.moving.queued").into_owned(), muted))
            }
            Move::Checking if !mailbox.service.is_password() && !is_back => {
                row.child(state(t!("sign_in.waiting").into_owned(), muted))
            }
            Move::Checking => row.child(state(t!("welcome.moving.checking").into_owned(), muted)),
            Move::Connected | Move::Known if cannot_send.is_some() => {
                let correct = Button::new(("correct", index), t!("welcome.moved.correct"))
                    .small()
                    .on_click(cx.listener(move |this, _, _, cx| this.enter_password(&account, cx)));
                let why = cannot_send.map(|it| it.short).unwrap_or_default();
                let words = state(t!("welcome.moved.cannot_send").into_owned(), palette.signal);
                row.child(
                    words
                        .id(("cannot-send", index))
                        .tooltip(Tooltip::of(why, None)),
                )
                .when(!is_moving, |row| row.child(correct))
            }
            Move::Connected | Move::Known => row
                .child(icon(IconName::Check, dp(16.), palette.accent))
                .child(state(
                    t!("welcome.moving.connected").into_owned(),
                    palette.text,
                )),
            Move::NeedsPassword => row
                .child(state(
                    t!("welcome.moving.needs_password").into_owned(),
                    muted,
                ))
                .when(!is_moving, |row| row.child(enter)),
            Move::NeedsBrowser => {
                let service = service_name(mailbox.service);
                let words = t!("welcome.moved.needs_browser", service = service).into_owned();
                match mailbox.fault {
                    // Its words need more room than the end of a row has.
                    Some(fault) => div().child(row.border_b_0()).child(
                        state(fault.to_owned(), palette.signal)
                            .pl(dp(34.))
                            .pb(dp(8.))
                            .border_b_1()
                            .border_color(palette.border),
                    ),
                    None => row.child(state(words, muted)),
                }
            }
            Move::Refused => row
                .child(state(
                    t!("welcome.moving.refused").into_owned(),
                    palette.signal,
                ))
                .when(!is_moving, |row| row.child(enter)),
            Move::Silent => {
                let again = Button::new(("again", index), t!("welcome.moved.retry"))
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.import.update(cx, ImportList::try_silent);
                    }));
                row.child(state(
                    t!("welcome.moving.silent").into_owned(),
                    palette.signal,
                ))
                .when(!is_moving, |row| row.child(again))
            }
        }
    }
}

/// A thin bar. It moves only when numbers arrive.
pub fn progress(share: f32, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .h(dp(4.))
        .w_full()
        .rounded(px(2.))
        .bg(palette.selected)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(px(2.))
                .bg(palette.accent),
        )
}
