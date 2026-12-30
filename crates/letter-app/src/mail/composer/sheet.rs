//! The sheet of a letter: its head, its text, what is worth a look, "Send".

use gpui::{AnyElement, Context, Div, Focusable, Window, div, prelude::*, px};
use letter_mail::{LARGEST_UPLOAD, Original};
use rust_i18n::t;

use super::{CONTEXT, Composer, InsertReply, RADIUS, SendLater};
use crate::{
    attention::TextLink,
    mail::{
        accept_files, attach_button,
        attachments::paste_files,
        case_card::air_mail,
        writing::{
            Editor, choose_reply, later_button, plan_line, reply_button, send_words, to_next_blank,
        },
    },
    session::Session,
    shared::{
        dates::DateLabel,
        keys::shortcut,
        palette::Palette,
        ui::{Button, IconButton, IconName, TypeScale, dp, text_field::Submit, writing_tools},
    },
    workspace::FocusNext,
};

/// The words before the fields, one below the other.
const NAMES: f32 = 84.;

impl Composer {
    fn row(name: &str, field: impl IntoElement, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(
                div()
                    .flex_none()
                    .w(dp(NAMES))
                    .truncate()
                    .text_color(Palette::of(cx).muted)
                    .child(name.to_owned()),
            )
            .child(div().flex_1().min_w_0().child(field))
    }

    fn head(&self, cx: &Context<Self>) -> Div {
        let more = (!self.has_copies).then(|| {
            TextLink::new(
                "add-copy",
                t!("compose.add_copies"),
                cx.listener(|this, _, window, cx| {
                    this.has_copies = true;
                    window.focus(&this.cc.focus_handle(cx), cx);
                    cx.notify();
                }),
            )
        });
        let to = Self::row(&t!("compose.to"), self.to.clone(), cx);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(dp(8.))
            .child(Self::row(
                &t!("compose.sender"),
                self.tools.sender.clone(),
                cx,
            ))
            .child(to.children(more))
            .when(self.has_copies, |this| {
                this.child(Self::row(&t!("compose.cc"), self.cc.clone(), cx))
                    .child(Self::row(&t!("compose.bcc"), self.bcc.clone(), cx))
            })
            .child(Self::row(&t!("compose.subject"), self.subject.clone(), cx))
    }

    /// What the user writes, the signature below it, and the earlier mail.
    fn page(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let has_signature = self.signature.is_known(cx);
        div()
            .id("compose-body")
            .flex_1()
            .min_h(dp(96.))
            .px(dp(12.))
            .py(dp(10.))
            .overflow_y_scroll()
            .rounded(px(7.))
            .border_1()
            .border_color(palette.bar)
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.body.focus_handle(cx), cx);
            }))
            .child(div().min_h(dp(72.)).child(self.body.clone()))
            .when(has_signature, |this| {
                this.child(
                    div()
                        .id("signature")
                        .pt(dp(12.))
                        .text_color(palette.muted)
                        .on_click(cx.listener(|this, _, window, cx| {
                            window.focus(&this.signature.field().focus_handle(cx), cx);
                            cx.stop_propagation();
                        }))
                        .child("--")
                        .child(self.signature.field().clone()),
                )
            })
            .children(self.original(cx))
    }

    fn note(&self, cx: &Context<Self>) -> Div {
        let stays_here = self.tools.files.read(cx).total() > LARGEST_UPLOAD as u64;
        let keeper = self.tools.keeper.read(cx);
        let (saved_at, has_failed) = (keeper.saved_at, keeper.has_failed);
        let saved = saved_at.map_or_else(
            || t!("compose.keeps"),
            |at| t!("drafts.saved_at", time = DateLabel::new(at).time()),
        );
        let note = if stays_here && saved_at.is_some() {
            format!("{saved} · {}", t!("drafts.files_here"))
        } else {
            saved.into_owned()
        };
        let palette = Palette::of(cx);
        let (note, color) = if has_failed {
            (t!("drafts.not_saved").into_owned(), palette.signal)
        } else {
            (note, palette.muted)
        };
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .type_note()
            .text_color(color)
            .child(note)
    }

    fn foot(&self, cx: &Context<Self>) -> Div {
        let is_blank = self.letter(cx).is_none_or(|letter| letter.is_blank());
        let is_held = self.tools.review.read(cx).may_be_passed();
        let send = Button::new("send", send_words(self, is_held))
            .icon(IconName::Send)
            .key(shortcut("↵"))
            .primary()
            .disabled(!self.is_ready(cx))
            .on_click(cx.listener(|this, _, _, cx| this.send(cx)));
        // Leaving keeps the draft in every case; the words say so before.
        let leave = Button::new("leave-compose", t!("compose.leave"))
            .key("Esc")
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::show_home);
            }));
        let delete = IconButton::new("delete-draft", IconName::Trash, t!("drafts.discard"))
            .on_click(cx.listener(|this, _, _, cx| this.discard(cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .child(attach_button(&self.tools.files))
            .child(writing_tools(&self.body, cx).child(reply_button(cx)))
            .when(!is_blank, |this| this.child(delete))
            .child(div().flex_1())
            .child(leave)
            .child(later_button(self.is_ready(cx), cx))
            .child(send)
    }

    fn title(&self) -> String {
        let draft = self.base.as_ref().map(|letter| &letter.draft);
        let original = draft.and_then(|draft| draft.original.as_ref());
        if let Some(Original::Forwarded(_) | Original::Attached(_)) = original {
            // The subject of the mail itself, however it is changed below.
            let subject = draft.map(|draft| draft.subject.as_str());
            let subject = subject.map(bare_subject).unwrap_or_default();
            return t!("compose.forward_title", subject = subject).into_owned();
        }
        let is_answer = self.base.as_ref().is_some_and(|it| it.answers.is_some());
        if is_answer {
            t!("compose.answer_title").into_owned()
        } else {
            t!("compose.title").into_owned()
        }
    }
}

/// Without the mark in front that says it is passed on.
fn bare_subject(subject: &str) -> &str {
    let marks = ["Fwd:", "FWD:", "Fw:", "FW:"];
    let bare = marks.iter().find_map(|mark| subject.strip_prefix(mark));
    bare.unwrap_or(subject).trim()
}

impl Composer {
    /// Tab goes from the recipients to the next field, over the link for more
    /// of them: who types on must not write into nothing.
    fn skip_link(&mut self, _: &FocusNext, window: &mut Window, cx: &mut Context<Self>) {
        let is_at_link = !self.has_copies && self.to.focus_handle(cx).is_focused(window);
        if to_next_blank(self, window, cx) {
            return;
        }
        if is_at_link {
            window.focus(&self.subject.focus_handle(cx), cx);
        } else {
            cx.propagate();
        }
    }
}

impl Render for Composer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_files = !self.tools.files.read(cx).is_empty();
        let has_lines = self.tools.review.read(cx).has_lines();
        let part = |part: AnyElement| div().flex_none().child(part);
        let surface = accept_files(div(), &self.tools.files, cx);
        // From every field, also from those that take Enter for themselves.
        let send = cx.listener(|this, _: &Submit, window: &mut Window, cx| {
            if window.modifiers().secondary(cx) {
                cx.stop_propagation();
                this.send(cx);
            }
        });
        paste_files(surface, &self.tools.files)
            .key_context(CONTEXT)
            .capture_action(send)
            .on_action(cx.listener(Self::skip_link))
            .on_action(cx.listener(|this, _: &InsertReply, _, cx| choose_reply(this, cx)))
            .on_action(cx.listener(|this, _: &SendLater, _, cx| {
                if this.is_ready(cx) {
                    this.ask_time(cx);
                }
            }))
            .relative()
            .size_full()
            .py(dp(20.))
            .pr(dp(24.))
            .pl(dp(32.))
            .flex()
            .flex_col()
            .gap(dp(12.))
            .type_body()
            // Not sent yet: the edge of the envelope.
            .child(air_mail(RADIUS, cx))
            .child(part(
                div()
                    .flex()
                    .items_baseline()
                    .gap(dp(16.))
                    .child(div().type_title().child(self.title()))
                    .child(self.note(cx).text_right())
                    .into_any_element(),
            ))
            .child(self.head(cx))
            .child(self.page(cx))
            .when(has_files, |this| {
                this.child(part(self.tools.files.clone().into_any_element()))
            })
            .when(has_lines, |this| {
                this.child(part(self.tools.review.clone().into_any_element()))
            })
            .child(part(self.tools.after.clone().into_any_element()))
            .children(plan_line(self, cx).map(|line| part(line.into_any_element())))
            .child(self.foot(cx))
    }
}
