use gpui::{ClipboardItem, Context, Div, Entity, SharedString, Window, div, prelude::*, px};
use letter_accounts::Account;
use letter_settings::Settings;
use rust_i18n::t;

use super::{super::row::row, ACCESS_LOG};
use crate::{
    accounts::account_stamp,
    app::presence::autostart,
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{Button, IconName, Tick, Toggle, TypeScale, dp, section_title},
    },
};

/// The accounts are chosen here one by one; at first none is.
pub struct ProgramsSection {
    session: Entity<Session>,
}

impl ProgramsSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        self.session
            .update(cx, |session, cx| session.change_settings(cx, change));
    }

    fn account(&self, index: usize, account: &Account, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let address = account.address.clone();
        let is_allowed = session.settings.programs.may_read(&address);
        let label = SharedString::from(format!("{}, {address}", account.name));
        let tick = Tick::new(
            ("program-account", index),
            label,
            is_allowed,
            cx.listener({
                let address = address.clone();
                move |this, on: &bool, _, cx| {
                    let on = *on;
                    this.change(cx, |settings| settings.programs.let_read(&address, on));
                }
            }),
        );
        choice(tick)
            .children(account_stamp(session, &account.id, 22.))
            .child(div().flex_none().child(account.name.clone()))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .type_note()
                    .text_color(Palette::of(cx).muted)
                    .child(address),
            )
    }

    /// What may be read, once anything may.
    fn choices(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let programs = &session.settings.programs;
        let is_any = session
            .accounts
            .iter()
            .any(|account| programs.may_read(&account.address));
        let accounts = session.accounts.iter().enumerate();
        let security = Tick::new(
            "program-security",
            t!("programs.security").into_owned(),
            programs.security_mail,
            cx.listener(|this, on: &bool, _, cx| {
                let on = *on;
                this.change(cx, |settings| settings.programs.security_mail = on);
            }),
        );
        let hint = |words: &str| {
            div()
                .type_note()
                .text_color(palette.muted)
                .child(t!(words).into_owned())
        };
        div()
            .py(dp(12.))
            .flex()
            .flex_col()
            .gap(dp(4.))
            .border_b_1()
            .border_color(palette.border)
            .child(t!("programs.accounts").into_owned())
            // Always one line, so that no tick moves away under the pointer.
            .child(hint(if is_any {
                "programs.others"
            } else {
                "programs.none"
            }))
            .children(accounts.map(|(index, account)| self.account(index, account, cx)))
            .child(
                choice(security).pt(dp(4.)).child(
                    div()
                        .min_w_0()
                        .child(t!("programs.security").into_owned())
                        .child(hint("programs.security_hint")),
                ),
            )
    }

    /// The command that a program is given.
    fn connecting(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let command = command();
        let copied = command.clone();
        let copy = Button::new("copy-command", t!("programs.copy"))
            .icon(IconName::Copy)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                this.session.update(cx, |session, cx| {
                    session.inform(t!("programs.copied"), cx);
                });
            }));
        div()
            .child(row(
                t!("programs.connect").into_owned(),
                Some(t!("programs.connect_hint").into_owned().into()),
                copy,
                cx,
            ))
            .child(
                div()
                    .mt(dp(8.))
                    .px(dp(12.))
                    .py(dp(8.))
                    .rounded(px(7.))
                    .bg(palette.raised)
                    .child(command),
            )
    }
}

impl Render for ProgramsSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_on = self.session.read(cx).settings.mcp_server;
        let title = t!("programs.serve").into_owned();
        let session = self.session.clone();
        let switch = Toggle::new("programs", title.clone(), is_on, move |on, _, cx| {
            session.update(cx, |session, cx| {
                session.change_settings(cx, |settings| settings.mcp_server = on);
            });
        });
        let log = Button::new("open-access-log", t!("act.open")).on_click(cx.listener(
            |this, _, _, cx| {
                this.session.update(cx, |session, cx| {
                    session.go_to(Page::Area(ACCESS_LOG), cx);
                });
            },
        ));
        div()
            .child(section_title(t!("programs.title").into_owned(), cx))
            .child(row(
                title,
                Some(t!("programs.serve_hint").into_owned().into()),
                switch,
                cx,
            ))
            .when(is_on, |this| {
                this.child(self.choices(cx)).child(self.connecting(cx))
            })
            // What was read stays to be seen after the switch is off.
            .child(row(
                t!("programs.log").into_owned(),
                Some(t!("programs.log_hint").into_owned().into()),
                log,
                cx,
            ))
    }
}

/// One line with a tick.
fn choice(tick: Tick) -> Div {
    div()
        .min_h(dp(32.))
        .flex()
        .items_center()
        .gap(dp(12.))
        .child(tick)
}

/// Letter may stand anywhere, so a program needs the whole path.
fn command() -> String {
    let program = autostart::program().ok();
    let program = program.map_or_else(|| "letter".into(), |path| path.display().to_string());
    if program.contains(' ') {
        format!("\"{program}\" mcp")
    } else {
        format!("{program} mcp")
    }
}
