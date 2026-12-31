//! What to do with the case, the most fitting first.

use chrono::Utc;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px};
use letter_attention::AnswerWay;
use rust_i18n::t;

use super::{
    super::{Reader, dossier::CaseFile},
    correction::Editing,
    facts::Correction,
    input::written,
};
use crate::{
    app::triage::Command,
    session::{Session, attention_state::Asking},
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{IconName, TypeScale, dp, focus_ring, icon},
    },
    welcome::tour::{Target, marked},
    workspace,
};

/// One action over the whole width of the card.
pub(super) struct Action {
    id: &'static str,
    icon: IconName,
    label: SharedString,
    note: Option<String>,
    key: &'static str,
}

impl Action {
    pub fn new(id: &'static str, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id,
            icon,
            label: label.into(),
            note: None,
            key: "",
        }
    }

    pub fn key(mut self, key: &'static str) -> Self {
        self.key = key;
        self
    }

    fn note(mut self, note: Option<String>) -> Self {
        self.note = note;
        self
    }

    pub fn show(
        self,
        is_primary: bool,
        cx: &Context<Reader>,
        act: impl Fn(&mut Reader, &mut gpui::Window, &mut Context<Reader>) + 'static,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let (fill, over, text, muted, border) = if is_primary {
            let accent = palette.accent;
            let on = palette.on_accent;
            (accent, palette.accent_hover, on, on, accent)
        } else {
            let paper = (palette.surface, palette.hover);
            (
                paper.0,
                paper.1,
                palette.text,
                palette.muted,
                palette.border_strong,
            )
        };
        div()
            .id(self.id)
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .w_full()
            .min_h(dp(32.))
            .px(dp(12.))
            .py(dp(5.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_color(text)
            .type_body()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .tab_index(0)
            .hover(|style| style.bg(over))
            .focus_visible(|style| style.shadow(focus_ring(palette.accent, palette.surface)))
            .on_click(cx.listener(move |this, _, window, cx| act(this, window, cx)))
            .child(icon(self.icon, dp(16.), text))
            // A note without room beside the label goes below it.
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(dp(8.))
                    .child(div().flex_auto().min_w_0().child(self.label))
                    .children(self.note.map(|note| {
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .type_note()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(muted)
                            .child(note)
                    })),
            )
            .child(
                div()
                    .min_w(dp(12.))
                    .type_note()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(muted)
                    .child(self.key),
            )
            .into_any_element()
    }
}

impl Reader {
    pub(super) fn actions(&self, file: &CaseFile, cx: &Context<Self>) -> Div {
        let who = file.organisation.as_ref();
        let who = who.map_or(&file.case.content.who, |known| &known.name);
        let way = file.answer_way();
        let is_by_mail = way == AnswerWay::Mail;
        let is_both = file.takes_mail_too();
        let is_in_panel = way == AnswerWay::Panel && !is_both;
        let has_panel = file.panel().is_some();

        let panel = has_panel.then(|| {
            Action::new(
                "open-panel",
                IconName::ExternalLink,
                t!("card.open_panel", who = who),
            )
            .key("O")
            .show(!is_by_mail && !is_both, cx, |this, _, cx| {
                this.act(Session::open_panel, cx)
            })
        });
        let save_panel = (file.answers_elsewhere() && !has_panel && !is_by_mail).then(|| {
            Action::new("save-panel", IconName::ExternalLink, t!("card.save_panel")).show(
                is_in_panel,
                cx,
                |this, window, cx| this.edit_panel(window, cx),
            )
        });
        let label = if is_in_panel {
            t!("card.answered_there")
        } else {
            t!("act.done")
        };
        let done =
            Action::new("done", IconName::Check, label)
                .key("D")
                .show(false, cx, |this, _, cx| {
                    this.act(Session::finish_current, cx)
                });
        let done = marked(Target::Done, done, cx).into_any_element();
        let note = is_in_panel.then(|| t!("card.may_not_count").into_owned());
        let reply = Action::new("reply", IconName::Reply, t!("card.reply"))
            .note(note)
            .key("R")
            .show(is_by_mail, cx, |this, window, cx| {
                this.focus_reply(window, cx)
            });
        let later = self.later_action(file, cx);
        let actions = if is_both {
            // Both ways count the same, so neither one stands out.
            [panel, Some(reply), Some(done), Some(later), save_panel]
        } else if is_in_panel || has_panel && !is_by_mail {
            [panel, save_panel, Some(done), Some(reply), Some(later)]
        } else {
            [Some(reply), Some(done), Some(later), panel, save_panel]
        };
        div()
            .pt(dp(12.))
            .flex()
            .flex_col()
            .gap(dp(6.))
            .children(actions.into_iter().flatten())
    }

    /// Putting off a case never goes beyond its date.
    fn later_action(&self, file: &CaseFile, cx: &Context<Self>) -> AnyElement {
        let due = file.case.content.due.as_ref().and_then(|due| due.at);
        let due = due.filter(|at| *at > Utc::now());
        let note = due.map(|at| t!("card.later_limit", date = DateLabel::new(at).moment()));
        Action::new("later-case", IconName::Clock, t!("act.later"))
            .note(note.map(std::borrow::Cow::into_owned))
            .key("L")
            .show(false, cx, |this, _, cx| {
                this.act(
                    |session, cx| session.ask_about_current(Asking::UntilWhen, cx),
                    cx,
                );
            })
    }

    /// The buttons do what the keys do.
    pub(in crate::mail) fn act(
        &self,
        change: fn(&mut Session, &mut Context<Session>),
        cx: &mut Context<Self>,
    ) {
        self.session.update(cx, change);
    }

    /// The two ways out of a card that is wrong.
    pub(super) fn not_right(&self, file: &CaseFile, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let link = |id: &'static str, label: String| {
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(label.clone())
                .rounded(px(4.))
                .text_color(palette.accent)
                .cursor_pointer()
                .tab_index(0)
                .hover(gpui::Styled::underline)
                .focus_visible(|style| style.shadow(focus_ring(palette.accent, palette.surface)))
                .child(label)
        };
        let item = file.item();
        div()
            .flex()
            .flex_wrap()
            .gap_x(dp(12.))
            .child(t!("card.not_right").into_owned())
            .child(
                link("no-case", t!("card.no_case").into_owned()).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let item = item.clone();
                        this.session.update(cx, |session, cx| {
                            session.decide_about(item, Command::NotACase, cx);
                        });
                    },
                )),
            )
            .child(
                link("other-date", t!("card.other_date").into_owned()).on_click(
                    cx.listener(|this, _, window, cx| this.correct(Correction::Date, window, cx)),
                ),
            )
    }

    /// Shown under the values while one of them is corrected.
    pub(super) fn editor(&self, file: &CaseFile, cx: &Context<Self>) -> Option<Div> {
        let editing = self.card.editing.as_ref()?;
        let palette = Palette::of(cx);
        let body = match editing {
            Editing::Date(field) => self.date_editor(file, field, cx),
            Editing::AnswerWay => Self::way_editor(file, cx),
            Editing::Panel(field) => Self::panel_editor(field, cx),
        };
        Some(
            body.on_action(
                cx.listener(|this, _: &workspace::Dismiss, _, cx| this.stop_editing(cx)),
            )
            .mt(dp(8.))
            .p(dp(10.))
            .flex()
            .flex_col()
            .gap(dp(8.))
            .rounded(px(7.))
            .bg(palette.raised),
        )
    }
}

impl CaseFile {
    /// What the user set counts before the words of a mail.
    pub fn answer_way(&self) -> AnswerWay {
        let set = self.organisation.as_ref().map(|known| known.answer_way);
        set.filter(|way| *way != AnswerWay::Unknown)
            .unwrap_or(self.case.content.answer_way)
    }

    /// The date as the user would write it.
    pub(super) fn written_date(&self) -> Option<String> {
        let at = self.case.content.due.as_ref()?.at?;
        Some(written(at))
    }
}
