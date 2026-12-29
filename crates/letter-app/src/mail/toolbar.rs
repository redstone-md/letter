use gpui::{AnyElement, App, Context, Div, SharedString, Window, div, prelude::*, px};
use letter_mail::{FolderRole, Message};
use rust_i18n::t;

mod room;

use super::{Reader, module_actions};
use crate::{
    accounts::account_stamp,
    session::{Page, Session, attention_state::Asking, writing::ForwardAs},
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{Button, IconButton, IconName, TypeScale, dp},
    },
};

/// From this width on the address stands beside its stamp.
const ADDRESS: f32 = 750.;
/// Longer addresses are cut.
const LONGEST_ADDRESS: f32 = 180.;

impl Reader {
    /// Actions on the open message, followed by those of modules.
    pub(super) fn toolbar(
        &self,
        message: &Message,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let session = self.session.read(cx);
        let is_spam = session.is_among_spam();
        let is_open = session.can_finish();
        let is_unclear = session.attention.unclear_row(&message.key).is_some();
        let back = self.back_label(cx);
        let act = |change: fn(&mut Session, &mut Context<Session>)| {
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
                this.session.update(cx, change);
            })
        };
        let spam = if is_spam {
            IconButton::new("not-spam", IconName::NotSpam, t!("action.not_spam"))
        } else {
            IconButton::new("spam", IconName::Spam, t!("action.spam"))
        };
        let has_words = self.fits_words(message, window, cx);
        let tool = |id, icon, label: std::borrow::Cow<'_, str>, key| {
            Tool::new(id, icon, &label, key, has_words)
        };
        let actions = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(dp(4.))
            .child(
                tool("toolbar-reply", IconName::Reply, t!("letter.reply"), "R")
                    .on_click(cx.listener(|this, _, window, cx| this.focus_reply(window, cx))),
            )
            .child(
                tool(
                    "toolbar-forward",
                    IconName::Forward,
                    t!("letter.forward"),
                    "F",
                )
                .on_click(cx.listener(|this, _, _, cx| this.forward_current(ForwardAs::Text, cx))),
            )
            .child(
                tool("archive", IconName::Archive, t!("action.archive"), "E").on_click(act(
                    |session, cx| {
                        session.move_current(FolderRole::Archive, cx);
                    },
                )),
            )
            .when(is_open, |this| {
                this.child(
                    tool("toolbar-done", IconName::Check, t!("act.done"), "D")
                        .on_click(act(Session::finish_current)),
                )
            })
            .when(is_unclear, |this| {
                this.child(
                    tool("needs-me", IconName::Bookmark, t!("act.needs_me"), "N")
                        .on_click(act(Session::raise_current)),
                )
                .child(
                    tool("visible", IconName::Eye, t!("act.stay_visible"), "S")
                        .on_click(act(Session::keep_current_visible)),
                )
            })
            .child(
                tool("later", IconName::Clock, t!("act.later"), "L").on_click(act(
                    |session, cx| {
                        session.ask_about_current(Asking::UntilWhen, cx);
                    },
                )),
            )
            .child(
                tool("why", IconName::Info, t!("act.why"), "W")
                    .on_click(act(Session::explain_current)),
            )
            .child(spam.key("B").on_click(act(Session::judge_current)))
            .child(
                IconButton::new("delete", IconName::Trash, t!("action.delete"))
                    .key("Del")
                    .on_click(act(Session::delete_one)),
            )
            .child(
                IconButton::new("star", IconName::Star, t!("action.star"))
                    .key("P")
                    .active(message.state.flagged)
                    .on_click(act(Session::star_current)),
            )
            .children(module_actions(&self.session, cx));
        // Where the mail came to and the way to the next one always have room.
        let ends = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(dp(4.))
            .children(self.account_of(message, window, cx))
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
            );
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
                    IconButton::new("back", IconName::Back, back)
                        .key("Esc")
                        .on_click(act(Session::close_reader)),
                )
            })
            .children(self.position(message, cx))
            .child(separator(cx))
            .child(actions)
            .child(ends)
    }

    /// The page that an open mail lies on.
    fn back_label(&self, cx: &Context<Self>) -> SharedString {
        let key = match self.session.read(cx).ground {
            Page::Now => "view.now",
            Page::Unclear => "place.unclear",
            Page::Later => "place.later",
            _ => "action.back",
        };
        t!(key).into_owned().into()
    }

    /// `1 of 4`, counted in the list that the message was opened from.
    fn position_words(&self, message: &Message, cx: &App) -> Option<String> {
        let session = self.session.read(cx);
        let (index, count) = if session.shows_attention() {
            let cursor = session.attention.cursor.as_ref()?;
            let items = session.attention_items();
            let index = items.iter().position(|item| item == cursor)?;
            (index, items.len())
        } else {
            (session.position(message.id)?, session.mail.rows.len())
        };
        let [index, count] = [index + 1, count].map(|number| grouped(number as u64));
        Some(t!("letter.position", index = index, count = count).into_owned())
    }

    fn position(&self, message: &Message, cx: &Context<Self>) -> Option<Div> {
        let words = self.position_words(message, cx)?;
        let color = Palette::of(cx).muted;
        Some(
            div()
                .px(dp(4.))
                .whitespace_nowrap()
                .type_note()
                .text_color(color)
                .child(words),
        )
    }

    /// The mailbox it came to.
    fn account_of(&self, message: &Message, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let is_roomy = !session.is_cramped
            && self
                .width
                .is_some_and(|width| width >= dp(ADDRESS).to_pixels(window.rem_size()));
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
                .children(account_stamp(session, &message.account, 16.))
                .when(is_roomy, |this| {
                    let address = account.address.clone();
                    this.child(div().max_w(dp(LONGEST_ADDRESS)).truncate().child(address))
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
    fn new(
        id: &'static str,
        icon: IconName,
        label: &str,
        key: &'static str,
        has_words: bool,
    ) -> Self {
        if has_words {
            let button = Button::new(id, label.to_owned()).icon(icon).key(key);
            Self::Words(button.small().quiet())
        } else {
            Self::Icon(IconButton::new(id, icon, label.to_owned()).key(key))
        }
    }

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
