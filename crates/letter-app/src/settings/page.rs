use gpui::{Context, Div, Entity, FontWeight, ScrollHandle, Window, div, prelude::*, px};
use letter_settings::Settings;
use rust_i18n::t;

use super::row::row;
use crate::{
    session::Session,
    shared::ui::{Button, SmoothScroll, Stamp, TextField, Toggle, section_title},
};

pub struct SettingsPage {
    pub(super) session: Entity<Session>,
    pub(super) ai_url: Entity<TextField>,
    pub(super) ai_model: Entity<TextField>,
    pub(super) ai_key: Entity<TextField>,
    scroll: ScrollHandle,
    smooth: SmoothScroll,
}

impl SettingsPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let options = session.read(cx).ai_options();
        let scroll = ScrollHandle::new();
        Self {
            smooth: SmoothScroll::new(&scroll),
            scroll,
            session,
            ai_url: cx.new(|cx| TextField::new(t!("ai.base_url"), cx).with_text(&options.base_url)),
            ai_model: cx.new(|cx| TextField::new(t!("ai.model"), cx).with_text(&options.model)),
            ai_key: cx.new(|cx| TextField::new(t!("ai.key"), cx).masked()),
        }
    }

    fn switch(
        &self,
        id: &'static str,
        on: bool,
        change: fn(&mut Settings, bool),
        cx: &Context<Self>,
    ) -> Div {
        let title = t!(format!("settings.{id}")).into_owned();
        let hint = t!(format!("settings.{id}_hint")).into_owned();
        let session = self.session.clone();
        let toggle = Toggle::new(id, title.clone(), on, move |on, _, cx| {
            session.update(cx, |session, cx| {
                session.change_settings(cx, |settings| change(settings, on));
            });
        });
        row(title, Some(hint.into()), toggle, cx)
    }

    fn mail(&self, cx: &Context<Self>) -> Div {
        let settings = &self.session.read(cx).settings;
        div()
            .child(section_title(t!("settings.mail").into_owned(), cx))
            .child(self.switch(
                "spam",
                settings.spam.move_automatically,
                |settings, on| settings.spam.move_automatically = on,
                cx,
            ))
            .child(self.switch(
                "pictures",
                settings.pictures.show_always,
                |settings, on| settings.pictures.show_always = on,
                cx,
            ))
            .child(self.switch(
                "mcp",
                settings.mcp_server,
                |settings, on| settings.mcp_server = on,
                cx,
            ))
    }

    fn accounts(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let accounts = session.accounts.iter().enumerate().map(|(index, account)| {
            let id = account.id.clone();
            let remove = Button::new(("remove-account", index), t!("settings.remove"))
                .disabled(!session.services.is_online)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.remove_account(&id, cx));
                }));
            let sign_in = (!account.sign_in.is_password()).then(|| {
                let service = account.sign_in;
                let (name, address) = (account.name.clone(), account.address.clone());
                // A closed browser gives no sign, so the wait can be ended here.
                let label = if session.is_signing_in() {
                    t!("sign_in.cancel")
                } else {
                    t!("sign_in.again")
                };
                Button::new(("sign-in-again", index), label)
                    .disabled(!session.services.is_online)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let (name, address) = (name.clone(), address.clone());
                        this.session.update(cx, |session, cx| {
                            if session.is_signing_in() {
                                session.cancel_sign_in(cx);
                            } else {
                                session.sign_in_with(service, name, address, cx, |_, _| {});
                            }
                        });
                    }))
            });
            row(
                account.address.clone(),
                Some(account.imap.host.clone().into()),
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(Stamp::new(account.address.clone(), px(34.)))
                    .children(sign_in)
                    .child(remove),
                cx,
            )
        });
        div()
            .child(section_title(t!("settings.accounts").into_owned(), cx))
            .children(accounts)
            .child(
                div()
                    .pt_2()
                    .text_size(px(12.5))
                    .child(t!("settings.remove_hint").into_owned()),
            )
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .id("settings-page")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .items_start()
            .justify_center()
            .child(
                div()
                    .w(px(640.))
                    .py_8()
                    .flex()
                    .flex_col()
                    .gap_8()
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("settings.title").into_owned()),
                    )
                    .child(self.appearance(cx))
                    .child(self.mail(cx))
                    .child(self.modules(cx))
                    .child(self.accounts(cx)),
            );
        self.smooth.wrap(page)
    }
}
