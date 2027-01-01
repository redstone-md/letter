//! Mailboxes that other mail programs know, before they are brought over.

use gpui::{AnyElement, App, Context, FontWeight, div, prelude::*};
use letter_settings::SetupStep;
use rust_i18n::t;

use super::{
    MailPage, Welcome,
    frame::{Page, busy_heading, heading},
};
use crate::{
    accounts::{Found, Move, service_name},
    shared::{
        palette::Palette,
        plural::plural,
        ui::{IconName, Stamp, Tick, TypeScale, dp, icon},
    },
};

impl Welcome {
    /// So many mailboxes would be brought over.
    pub(super) fn ticked(&self, cx: &App) -> usize {
        let found = self.import.read(cx).found(cx);
        let open = found
            .iter()
            .filter(|it| it.is_chosen && !matches!(it.state, Move::Known | Move::Connected));
        open.count()
    }

    /// The heading of the page, also for a screen reader.
    pub(super) fn title(&self, step: SetupStep, cx: &App) -> String {
        let import = self.import.read(cx);
        match step {
            SetupStep::Start => t!("welcome.start.title").into_owned(),
            SetupStep::Alerts => t!("welcome.alerts.title").into_owned(),
            SetupStep::Watch => t!("welcome.watch.title").into_owned(),
            SetupStep::Mail => match self.page {
                MailPage::Found if import.is_searching() => {
                    t!("welcome.found.searching").into_owned()
                }
                MailPage::Found => plural("welcome.found.title", import.found(cx).len() as u64),
                MailPage::Moving => self.moving_title(cx),
                MailPage::Where => t!("welcome.where.title").into_owned(),
                MailPage::Guide => self.guide_title(cx),
                MailPage::Joined => self.joined_title(cx),
            },
        }
    }

    pub(super) fn found(&self, cx: &Context<Self>) -> Page {
        let title = self.title(SetupStep::Mail, cx);
        let import = self.import.read(cx);
        let other = t!("welcome.found.other").into_owned();
        if import.is_searching() {
            let words = title.clone();
            let page = Page::new(busy_heading(heading(title, None, cx), words));
            return page.out(other, |this, _, cx| this.show_page(MailPage::Where, cx));
        }
        let palette = Palette::of(cx);
        let programs = import.programs();
        let found = import.found(cx);
        let mut open = found.iter().map(|it| it.service);
        let hint = match programs.as_slice() {
            all if !open.any(|service| service.is_password()) => {
                t!("welcome.found.hint_browser", programs = all.join(", "))
            }
            [program] if import.brings_passwords() => {
                t!("welcome.found.hint", program = program)
            }
            [program] => t!("welcome.found.hint_without", program = program),
            several => t!("welcome.found.hint_several", programs = several.join(", ")),
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut index = 0;
        for program in &programs {
            if programs.len() > 1 {
                rows.push(
                    div()
                        .pt(dp(16.))
                        .pb(dp(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(*program)
                        .into_any_element(),
                );
            }
            for mailbox in found.iter().filter(|it| it.source == *program) {
                rows.push(self.found_row(index, mailbox, cx));
                index += 1;
            }
        }
        let keychain = import.brings_passwords().then(|| {
            div()
                .mt(dp(16.))
                .flex()
                .gap(dp(10.))
                .child(
                    div()
                        .pt(dp(2.))
                        .child(icon(IconName::Key, dp(16.), palette.ink)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(palette.muted)
                        .child(t!("welcome.found.keychain").into_owned()),
                )
        });
        let primary = import.asks_primary(cx).then(|| {
            let part = import.primary_part(cx);
            part.mt(dp(20.))
        });
        let ticked = self.ticked(cx);
        let content = div()
            .child(heading(title, Some(hint.into_owned()), cx))
            .child(
                div()
                    .mt(dp(20.))
                    .border_t_1()
                    .border_color(palette.border)
                    .children(rows),
            )
            .children(primary)
            .children(keychain)
            .children(self.left_behind(cx));
        let is_online = self.session.read(cx).services.is_online;
        Page::new(content)
            .out(other, |this, _, cx| this.show_page(MailPage::Where, cx))
            .next(
                plural("welcome.found.move", ticked as u64),
                ticked > 0 && is_online,
            )
    }

    fn found_row(&self, index: usize, mailbox: &Found, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let account = mailbox.account;
        let is_here = matches!(mailbox.state, Move::Known | Move::Connected);
        let words = match mailbox.state {
            Move::Known | Move::Connected => t!("welcome.found.already"),
            _ if !mailbox.service.is_password() => {
                let service = service_name(mailbox.service);
                t!("welcome.found.with_service", service = service)
            }
            Move::Open(true) => t!("welcome.found.with_password"),
            _ => t!("welcome.found.needs_sign_in"),
        };
        let id = account.id.clone();
        let tick = Tick::new(
            ("tick", index),
            account.address.clone(),
            mailbox.is_chosen && !is_here,
            cx.listener(move |this, on: &bool, _, cx| {
                let (id, on) = (id.clone(), *on);
                this.import
                    .update(cx, |import, cx| import.choose(&id, on, cx));
            }),
        );
        let id = account.id.clone();
        let is_chosen = mailbox.is_chosen;
        div()
            .id(("found", index))
            .h(dp(36.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .border_b_1()
            .border_color(palette.border)
            .map(|row| {
                if is_here {
                    return row.text_color(palette.muted).child(icon(
                        IconName::Check,
                        dp(16.),
                        palette.muted,
                    ));
                }
                row.hover(|style| style.bg(palette.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.import
                            .update(cx, |import, cx| import.choose(&id, !is_chosen, cx));
                    }))
                    // The tick stands for itself, or a click on it would count twice.
                    .child(
                        div()
                            .id(("tick-box", index))
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(tick),
                    )
            })
            .child(Stamp::new(&account.stamp, 22.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(account.address.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .type_note()
                    .text_color(palette.muted)
                    .child(words.into_owned()),
            )
            .into_any_element()
    }
}
