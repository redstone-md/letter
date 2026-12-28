use gpui::{AnyElement, Context, Div, div, prelude::*, px};
use letter_mail::{FolderRole, Message};
use letter_spam::Verdict;
use rust_i18n::t;

use super::{Reader, module_actions};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconButton, IconName, Stamp, TypeScale, dp},
    },
};

impl Reader {
    /// Actions on the open message, followed by those of modules.
    pub(super) fn toolbar(&self, message: &Message, cx: &mut Context<Self>) -> Div {
        let id = message.id;
        let is_spam = self
            .session
            .read(cx)
            .mail
            .folders
            .iter()
            .any(|folder| folder.id == message.folder && folder.role == FolderRole::Spam);
        let is_open = self.open_item(cx).is_some();
        let act = |change: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
                this.session.update(cx, change);
            })
        };
        let spam = if is_spam {
            IconButton::new("not-spam", IconName::NotSpam, t!("action.not_spam"))
                .on_click(act(|session, cx| session.judge_open(Verdict::Wanted, cx)))
        } else {
            IconButton::new("spam", IconName::Spam, t!("action.spam"))
                .on_click(act(|session, cx| session.judge_open(Verdict::Spam, cx)))
        };
        div()
            .h(dp(48.))
            .px(dp(16.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(4.))
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .when(self.session.read(cx).is_wide(), |this| {
                this.child(
                    IconButton::new("back", IconName::Back, t!("action.back"))
                        .key("Esc")
                        .on_click(act(Session::close_reader)),
                )
            })
            .children(self.position(message, cx))
            .child(separator(cx))
            .child(
                self.tool(
                    "toolbar-reply",
                    IconName::Reply,
                    &t!("letter.reply"),
                    "R",
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| this.focus_reply(window, cx))),
            )
            .child(
                self.tool("archive", IconName::Archive, &t!("action.archive"), "E", cx)
                    .on_click(act(|session, cx| {
                        session.move_current(FolderRole::Archive, cx);
                    })),
            )
            .when(is_open, |this| {
                this.child(
                    self.tool("toolbar-done", IconName::Check, &t!("act.done"), "D", cx)
                        .on_click(cx.listener(|this, _, _, cx| this.finish(cx))),
                )
            })
            .child(spam)
            .child(
                IconButton::new("delete", IconName::Trash, t!("action.delete"))
                    .key("Del")
                    .on_click(act(|session, cx| {
                        session.move_current(FolderRole::Trash, cx);
                    })),
            )
            .child(
                IconButton::new("star", IconName::Star, t!("action.star"))
                    .active(message.state.flagged)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session
                            .update(cx, |session, cx| session.toggle_flag(id, cx));
                    })),
            )
            .child(div().flex_1())
            .children(module_actions(&self.session, cx))
            .children(self.account_of(message, cx))
            .child(separator(cx))
            .child(
                IconButton::new("newer", IconName::ChevronUp, t!("action.previous"))
                    .key("↑")
                    .on_click(act(|session, cx| session.step(false, cx))),
            )
            .child(
                IconButton::new("older", IconName::ChevronDown, t!("action.next"))
                    .key("↓")
                    .on_click(act(|session, cx| session.step(true, cx))),
            )
    }

    /// With its words where there is room for them.
    fn tool(
        &self,
        id: &'static str,
        icon: IconName,
        label: &str,
        key: &'static str,
        cx: &Context<Self>,
    ) -> Tool {
        if self.has_wide_toolbar(cx) {
            let button = Button::new(id, label.to_owned()).icon(icon).key(key);
            Tool::Words(button.small().quiet())
        } else {
            Tool::Icon(IconButton::new(id, icon, label.to_owned()).key(key))
        }
    }

    /// `1 of 4`, counted in the list that the message was opened from.
    fn position(&self, message: &Message, cx: &Context<Self>) -> Option<Div> {
        let listed = &self.session.read(cx).mail.messages;
        let index = listed.iter().position(|other| other.id == message.id)?;
        let words = t!("letter.position", index = index + 1, count = listed.len());
        let color = Palette::of(cx).muted;
        Some(
            div()
                .px(dp(4.))
                .whitespace_nowrap()
                .type_note()
                .text_color(color)
                .child(words.into_owned()),
        )
    }

    /// The mailbox it came to.
    fn account_of(&self, message: &Message, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let is_roomy = !session.is_cramped;
        let account = session.account(&message.account)?;
        Some(
            div()
                .min_w_0()
                .px(dp(4.))
                .flex()
                .items_center()
                .gap(dp(8.))
                .type_note()
                .text_color(Palette::of(cx).muted)
                .child(Stamp::new(&account.stamp, 16.))
                .when(is_roomy, |this| {
                    this.child(div().min_w_0().truncate().child(account.name.clone()))
                }),
        )
    }
}

/// The same action as a sign or in words.
enum Tool {
    Icon(IconButton),
    Words(Button),
}

impl Tool {
    fn on_click(
        self,
        act: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        match self {
            Self::Icon(button) => button.on_click(act).into_any_element(),
            Self::Words(button) => button.on_click(act).into_any_element(),
        }
    }
}

fn separator(cx: &gpui::App) -> Div {
    div()
        .w(px(1.))
        .h(dp(20.))
        .mx(dp(4.))
        .bg(Palette::of(cx).border)
}
