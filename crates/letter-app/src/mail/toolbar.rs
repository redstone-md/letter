use gpui::{App, Context, Div, SharedString, Window, div, prelude::*, px};
use letter_accounts::AccountId;
use letter_attention::MessageKey;
use letter_mail::{FolderRole, Message, MessageId};
use rust_i18n::t;

mod room;
mod tool;

use self::tool::Tool;
use super::{Reader, module_actions};
use crate::{
    accounts::account_stamp,
    session::{Page, Session, attention_state::Asking, writing::ForwardAs},
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{IconButton, IconName, TypeScale, dp},
    },
};

/// From this width on the address stands beside its stamp.
const ADDRESS: f32 = 750.;
/// Longer addresses are cut.
const LONGEST_ADDRESS: f32 = 180.;

/// What the toolbar knows of the open mail. A row of a list knows it before the
/// mail itself was read.
pub(super) struct Opened {
    pub id: MessageId,
    pub key: Option<MessageKey>,
    pub account: Option<AccountId>,
    pub is_flagged: bool,
    /// The mail is late, and what needs its text is switched off.
    pub is_late: bool,
}

impl From<&Message> for Opened {
    fn from(message: &Message) -> Self {
        Self {
            id: message.id,
            key: Some(message.key.clone()),
            account: Some(message.account.clone()),
            is_flagged: message.state.flagged,
            is_late: false,
        }
    }
}

impl Reader {
    /// Actions on the open message, followed by those of modules.
    pub(super) fn toolbar(&self, mail: &Opened, window: &Window, cx: &mut Context<Self>) -> Div {
        let session = self.session.read(cx);
        let is_spam = session.is_among_spam();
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
        let tools = self.tools(mail, cx);
        let labels: Vec<_> = tools.iter().map(|tool| tool.label.as_str()).collect();
        let wordy = self.wordy_tools(&labels, mail, window, cx);
        let tools = tools.into_iter().enumerate();
        let tools = tools.map(|(index, tool)| tool.draw(index < wordy, cx));
        let modules = module_actions(&self.session, cx).into_iter();
        let actions = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(dp(4.))
            .children(tools)
            .child(spam.key("B").on_click(act(Session::judge_current)))
            .child(
                IconButton::new("delete", IconName::Trash, t!("action.delete"))
                    .key("Del")
                    .on_click(act(Session::delete_one)),
            )
            .child(
                IconButton::new("star", IconName::Star, t!("action.star"))
                    .key("P")
                    .active(mail.is_flagged)
                    .on_click(act(Session::star_current)),
            )
            .children(modules.map(|action| action.disabled(mail.is_late)));
        // Where the mail came to and the way to the next one always have room.
        let ends = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(dp(4.))
            .children(self.account_of(mail, window, cx))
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
            .children(self.position(mail.id, cx))
            .child(separator(cx))
            .child(actions)
            .child(ends)
    }

    /// What can say its name where there is room, the usual ones first.
    fn tools(&self, mail: &Opened, cx: &Context<Self>) -> Vec<Tool> {
        let session = self.session.read(cx);
        let tool =
            |icon, name: &'static str, key, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                Tool {
                    name,
                    icon,
                    label: t!(name).into_owned(),
                    key,
                    is_off: false,
                    act: Box::new(cx.listener(move |this, _, window, cx| act(this, window, cx))),
                }
            };
        let mut tools = vec![
            tool(IconName::Reply, "letter.reply", "R", |this, window, cx| {
                this.focus_reply(window, cx)
            }),
            tool(IconName::Forward, "letter.forward", "F", |this, _, cx| {
                this.forward_current(ForwardAs::Text, cx);
            }),
            tool(IconName::Archive, "action.archive", "E", |this, _, cx| {
                let archive = |session: &mut Session, cx: &mut Context<Session>| {
                    session.move_current(FolderRole::Archive, cx);
                };
                this.session.update(cx, archive);
            }),
        ];
        if session.can_finish() {
            tools.push(tool(IconName::Check, "act.done", "D", |this, _, cx| {
                this.session.update(cx, Session::finish_current);
            }));
        }
        let key = mail.key.as_ref();
        if key.is_some_and(|key| session.attention.unclear_row(key).is_some()) {
            tools.push(tool(
                IconName::Bookmark,
                "act.needs_me",
                "N",
                |this, _, cx| {
                    this.session.update(cx, Session::raise_current);
                },
            ));
            tools.push(tool(
                IconName::Eye,
                "act.stay_visible",
                "S",
                |this, _, cx| {
                    this.session.update(cx, Session::keep_current_visible);
                },
            ));
        }
        tools.push(tool(IconName::Clock, "act.later", "L", |this, _, cx| {
            let ask = |session: &mut Session, cx: &mut Context<Session>| {
                session.ask_about_current(Asking::UntilWhen, cx);
            };
            this.session.update(cx, ask);
        }));
        tools.push(tool(IconName::Info, "act.why", "W", |this, _, cx| {
            this.session.update(cx, Session::explain_current);
        }));
        let translate = if self.is_translated(mail.id, cx) {
            "translation.show_original"
        } else {
            "translation.button"
        };
        tools.push(tool(IconName::Languages, translate, "T", |this, _, cx| {
            this.session.update(cx, Session::translate_current);
        }));
        for tool in &mut tools {
            let needs_text = ["letter.forward", translate].contains(&tool.name);
            tool.is_off = mail.is_late && needs_text;
        }
        tools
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
    fn position_words(&self, id: MessageId, cx: &App) -> Option<String> {
        let session = self.session.read(cx);
        let (index, count) = if session.shows_attention() {
            let cursor = session.attention.cursor.as_ref()?;
            let items = session.attention_items();
            let index = items.iter().position(|item| item == cursor)?;
            (index, items.len())
        } else {
            (session.position(id)?, session.mail.rows.len())
        };
        let [index, count] = [index + 1, count].map(|number| grouped(number as u64));
        Some(t!("letter.position", index = index, count = count).into_owned())
    }

    fn position(&self, id: MessageId, cx: &Context<Self>) -> Option<Div> {
        let words = self.position_words(id, cx)?;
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
    fn account_of(&self, mail: &Opened, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let is_roomy = !session.is_cramped
            && self
                .width
                .is_some_and(|width| width >= dp(ADDRESS).to_pixels(window.rem_size()));
        let account = session.account(mail.account.as_ref()?)?;
        Some(
            div()
                .min_w_0()
                .px(dp(4.))
                .flex()
                .items_center()
                .gap(dp(8.))
                .type_note()
                .text_color(Palette::of(cx).muted)
                .children(account_stamp(session, &account.id, 16.))
                .when(is_roomy, |this| {
                    let address = account.address.clone();
                    this.child(div().max_w(dp(LONGEST_ADDRESS)).truncate().child(address))
                }),
        )
    }
}

fn separator(cx: &gpui::App) -> Div {
    div()
        .w(px(1.))
        .h(dp(20.))
        .mx(dp(4.))
        .bg(Palette::of(cx).border)
}
