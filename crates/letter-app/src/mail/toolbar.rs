use gpui::{Context, Div, div, prelude::*, px};
use letter_mail::{FolderRole, Message};
use letter_spam::Verdict;
use rust_i18n::t;

use super::{Reader, module_actions};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{IconButton, IconName},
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
            .h(px(52.))
            .px_3()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .when(self.session.read(cx).is_wide(), |this| {
                this.child(
                    IconButton::new("back", IconName::Back, t!("action.back"))
                        .on_click(act(Session::close_reader)),
                )
                .child(separator(cx))
            })
            .child(
                IconButton::new("archive", IconName::Archive, t!("action.archive")).on_click(act(
                    |session, cx| session.move_current(FolderRole::Archive, cx),
                )),
            )
            .child(spam)
            .child(
                IconButton::new("delete", IconName::Trash, t!("action.delete")).on_click(act(
                    |session, cx| session.move_current(FolderRole::Trash, cx),
                )),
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
            .child(separator(cx))
            .child(
                IconButton::new("newer", IconName::ChevronUp, t!("action.previous"))
                    .on_click(act(|session, cx| session.step(false, cx))),
            )
            .child(
                IconButton::new("older", IconName::ChevronDown, t!("action.next"))
                    .on_click(act(|session, cx| session.step(true, cx))),
            )
    }
}

fn separator(cx: &gpui::App) -> Div {
    div().w(px(1.)).h(px(20.)).mx_1().bg(Palette::of(cx).border)
}
