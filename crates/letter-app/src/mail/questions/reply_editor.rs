//! One saved reply: its name, its subject, its text with the places to fill in,
//! and its files.

use std::path::PathBuf;

use gpui::{App, Context, Div, Entity, FocusHandle, Focusable, Window, div, prelude::*, px};
use letter_settings::SavedReply;
use rust_i18n::t;

use super::{
    host::Sheet,
    parts::{fault, foot, head},
};
use crate::{
    mail::{AttachmentTray, attach_button},
    session::{Session, writing::LetterFile},
    shared::{
        palette::Palette,
        ui::{Button, IconName, TextField, TextFieldEvent, TypeScale, dp, text_field::Submit},
    },
};

/// The words before the fields, one below the other.
const NAMES: f32 = 84.;

pub struct ReplyEditor {
    session: Entity<Session>,
    focus: FocusHandle,
    name: Entity<TextField>,
    subject: Entity<TextField>,
    text: Entity<TextField>,
    files: Entity<AttachmentTray>,
    /// Files that the reply names and that are not on the disk.
    missing: Vec<PathBuf>,
    reply: SavedReply,
    /// The name of the reply that is changed.
    former: Option<String>,
    fault: Option<String>,
}

impl ReplyEditor {
    pub fn new(
        session: Entity<Session>,
        reply: SavedReply,
        former: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subject = reply.subject.clone().unwrap_or_default();
        let name = cx.new(|cx| TextField::new("replies.name", cx).with_text(&reply.name));
        let subject = cx.new(|cx| TextField::new("replies.subject", cx).with_text(&subject));
        let text = cx.new(|cx| {
            TextField::new("replies.text", cx)
                .multiline(false)
                .frameless()
                .formatted()
                .with_text(&reply.text)
        });
        for field in [&name, &subject, &text] {
            cx.subscribe(field, |this, _, event, cx| match event {
                TextFieldEvent::Submitted => this.save(cx),
                TextFieldEvent::Changed => {
                    this.fault = None;
                    cx.notify();
                }
            })
            .detach();
        }
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |_, _, cx| cx.notify()).detach();
        let this = Self {
            session,
            focus: cx.focus_handle(),
            name,
            subject,
            text,
            files,
            missing: Vec::new(),
            reply,
            former,
            fault: None,
        };
        this.show_files(cx);
        this
    }

    fn show_files(&self, cx: &mut Context<Self>) {
        let reply = self.reply.clone();
        let looking = cx.background_spawn(async move { (reply.missing_files(), reply.files) });
        cx.spawn(async move |this, cx| {
            let (missing, files) = looking.await;
            this.update(cx, |this, cx| {
                this.files.update(cx, |tray, cx| tray.add(&files, cx));
                this.missing = missing;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let subject = self.subject.read(cx).text().trim().to_owned();
        let files = self.files.read(cx).files().into_iter();
        let files = files.filter_map(|file| match file {
            LetterFile::OnDisk(path) => Some(path),
            LetterFile::Kept(_) => None,
        });
        let reply = SavedReply {
            name: self.name.read(cx).text().to_owned(),
            subject: (!subject.is_empty()).then_some(subject),
            text: self.text.read(cx).text().trim_end().to_owned(),
            files: files.collect(),
            ..self.reply.clone()
        };
        let (this, former) = (cx.entity().downgrade(), self.former.clone());
        self.session.update(cx, |session, cx| {
            session.save_reply(reply, former, cx, move |fault, cx| {
                this.update(cx, |this, cx| {
                    if fault.is_none() {
                        this.session.update(cx, Session::end_question);
                    }
                    this.fault = fault;
                    cx.notify();
                })
                .ok();
            });
        });
    }

    fn row(name: String, field: impl IntoElement, cx: &App) -> Div {
        let name = div()
            .flex_none()
            .w(dp(NAMES))
            .truncate()
            .text_color(Palette::of(cx).muted)
            .child(name);
        div()
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(name)
            .child(div().flex_1().min_w_0().child(field))
    }

    /// Puts a place to fill in at the cursor.
    fn blank_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let label = t!(format!("replies.blank.{id}"));
        Button::new(id, label)
            .small()
            .icon(IconName::Plus)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.text.update(cx, |field, cx| {
                    let start = field.selection().start;
                    if id == "name" {
                        return field.insert_text("{name}", window, cx);
                    }
                    let question = t!("replies.blank.example");
                    field.insert_text(&format!("{{ask: {question}}}"), window, cx);
                    let start = start + "{ask: ".len();
                    field.select_part(start..start + question.len(), window, cx);
                });
            }))
    }

    fn page(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let text = self.text.focus_handle(cx);
        div()
            .rounded(px(7.))
            .border_1()
            .border_color(palette.bar)
            .bg(palette.surface)
            .child(
                div()
                    .id("reply-text")
                    .h(dp(180.))
                    .p(dp(10.))
                    .overflow_y_scroll()
                    .on_click(move |_, window, cx| window.focus(&text, cx))
                    .child(self.text.clone()),
            )
    }
}

impl Sheet for ReplyEditor {
    const WIDTH: f32 = 640.;

    fn title(&self) -> String {
        if self.former.is_some() {
            t!("replies.change").into_owned()
        } else {
            t!("replies.new").into_owned()
        }
    }

    fn frame_focus(&self) -> FocusHandle {
        self.focus.clone()
    }
}

impl Focusable for ReplyEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

impl Render for ReplyEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note = |words: String| {
            let line = div().type_note().text_color(Palette::of(cx).muted);
            line.child(words)
        };
        let missing = self.missing.iter().map(|file| {
            let words = t!("replies.file_gone", file = file.display());
            div().child(fault(words.into_owned(), cx))
        });
        let missing: Vec<_> = missing.collect();
        let has_files = !self.files.read(cx).is_empty();
        let save = Button::new("save-reply", t!("replies.save"))
            .key(crate::shared::keys::shortcut("↵"))
            .primary()
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        div()
            .track_focus(&self.focus)
            .key_context("ReplyEditor")
            .capture_action(cx.listener(|this, _: &Submit, window: &mut Window, cx| {
                if window.modifiers().secondary(cx) {
                    cx.stop_propagation();
                    this.save(cx);
                }
            }))
            .type_body()
            .child(head(self.title(), None::<String>, cx))
            .child(
                div()
                    .px(dp(24.))
                    .pb(dp(16.))
                    .flex()
                    .flex_col()
                    .gap(dp(10.))
                    .child(Self::row(
                        t!("replies.name").into_owned(),
                        self.name.clone(),
                        cx,
                    ))
                    .child(Self::row(
                        t!("replies.subject").into_owned(),
                        self.subject.clone(),
                        cx,
                    ))
                    .child(self.page(cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dp(8.))
                            .child(self.blank_button("name", cx))
                            .child(self.blank_button("ask", cx))
                            .child(div().flex_1())
                            .child(attach_button(&self.files)),
                    )
                    .child(note(t!("replies.blank.hint").into_owned()))
                    .when(has_files, |this| this.child(self.files.clone()))
                    .children(missing)
                    .children(self.fault.clone().map(|text| fault(text, cx))),
            )
            .child(foot(&self.session, None, save, cx))
    }
}
