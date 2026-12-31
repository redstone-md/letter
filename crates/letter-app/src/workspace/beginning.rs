//! What the pages show before there is any mail.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::Workspace;
use crate::{
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp, icon},
    },
    welcome::{place_of, step_name},
};

impl Workspace {
    /// In place of Now, Mail and Messenger. An unreadable file of accounts is
    /// not the same as no accounts.
    pub(super) fn beginning(&self, page: Page, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let is_here = matches!(page, Page::Now | Page::Mail)
            && session.accounts.is_empty()
            && !session.presence.are_accounts_unknown;
        if !is_here {
            return None;
        }
        let act = |change: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(
                move |this: &mut Self, _: &gpui::ClickEvent, _: &mut gpui::Window, cx| {
                    this.update(cx, change);
                },
            )
        };
        let palette = Palette::of(cx);
        let unfinished = session.unfinished_step();
        let (title, hint) = match unfinished {
            Some(step) => (
                t!("welcome.unfinished.title"),
                format!("{}: {}", place_of(session, step), step_name(step)),
            ),
            None => (
                t!("welcome.empty.title"),
                t!("welcome.empty.hint").into_owned(),
            ),
        };
        let begin = if unfinished.is_some() {
            t!("welcome.unfinished.go")
        } else {
            t!("welcome.empty.start")
        };
        let look = unfinished.is_none().then(|| {
            Button::new("look", t!("welcome.opening.look"))
                .large()
                .on_click(act(Session::start_example))
        });
        let page = div()
            .size_full()
            .p(dp(24.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_center()
            .type_body()
            .child(icon(IconName::Mail, dp(32.), palette.ink))
            .child(div().mt(dp(20.)).type_title().child(title.into_owned()))
            .child(
                div()
                    .mt(dp(8.))
                    .max_w(dp(400.))
                    .text_color(palette.muted)
                    .child(hint),
            )
            .child(
                div()
                    .mt(dp(20.))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(dp(8.))
                    .child(
                        Button::new("begin", begin)
                            .primary()
                            .large()
                            .on_click(act(Session::go_on_with_setup)),
                    )
                    .children(look),
            );
        Some(page)
    }
}
