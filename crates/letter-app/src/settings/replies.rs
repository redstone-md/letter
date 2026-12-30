//! The saved replies: each with "Change" and "Remove".

use gpui::{Context, Entity, Window, div, prelude::*};
use letter_language::Language;
use letter_settings::SavedReply;
use rust_i18n::t;

use super::row::row;
use crate::{
    mail::questions::Question,
    session::{Session, writing::SavedReplies},
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconButton, IconName, TypeScale, dp, section_title},
    },
};

pub struct RepliesSection {
    session: Entity<Session>,
}

impl RepliesSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        session.update(cx, Session::read_saved_replies);
        Self { session }
    }

    fn edit(&self, reply: SavedReply, former: Option<String>, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.put_question(Question::EditReply(reply, former), cx);
        });
    }

    fn line(&self, index: usize, reply: &SavedReply, cx: &Context<Self>) -> gpui::Div {
        let (name, changed) = (reply.name.clone(), reply.clone());
        let change = Button::new(("change-reply", index), t!("replies.change_this"))
            .small()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(changed.clone(), Some(changed.name.clone()), cx);
            }));
        let label = t!("replies.remove", name = name);
        let remove = IconButton::new(("remove-reply", index), IconName::Trash, label).on_click(
            cx.listener(move |this, _, _, cx| {
                let name = name.clone();
                this.session
                    .update(cx, |session, cx| session.remove_reply(name, cx));
            }),
        );
        let control = div().flex().flex_none().items_center().gap(dp(8.));
        let first = reply.text.lines().find(|line| !line.trim().is_empty());
        row(
            reply.name.clone(),
            first.map(|line| line.trim().to_owned().into()),
            control.child(change).child(remove),
            cx,
        )
    }
}

impl Render for RepliesSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let shown = session.area::<SavedReplies>();
        let list = shown.map(|shown| shown.list.clone()).unwrap_or_default();
        let trouble = shown.and_then(|shown| shown.fault.clone());
        let lines = list.iter().enumerate();
        let lines: Vec<_> = lines.map(|(index, it)| self.line(index, it, cx)).collect();
        let new = Button::new("new-reply", t!("replies.new"))
            .icon(IconName::Plus)
            .on_click(cx.listener(|this, _, _, cx| {
                let begun = SavedReply {
                    language: Language::current().tag().to_owned(),
                    ..SavedReply::default()
                };
                this.edit(begun, None, cx);
            }));
        let hint = div()
            .py(dp(8.))
            .type_note()
            .text_color(Palette::of(cx).muted)
            .child(t!("replies.hint").into_owned());
        div()
            .child(section_title(t!("replies.title").into_owned(), cx))
            .child(hint)
            .children(trouble.map(FaultLine::new))
            .children(lines)
            .child(div().py(dp(12.)).flex().child(new))
    }
}
