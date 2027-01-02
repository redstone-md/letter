use gpui::{Context, Div, Entity, FontWeight, Stateful, Window, div, prelude::*, px};
use rust_i18n::t;

use crate::{
    session::{Offer, Session, not_answered},
    shared::{
        keys::shortcut,
        palette::Palette,
        patience::{Patience, Sign},
        ui::{IconButton, IconName, Tooltip, TypeScale, Working, dp, icon, inner_ring},
    },
    welcome::tour::{Target, target},
};

/// Of words that were typed without a field.
const SHOWN_LETTERS: usize = 24;
/// A notice of a word or two stays on one line.
const SHORT: usize = 16;
const SHORT_ROOM: f32 = 128.;

/// The answer to the last action, in the title bar, where it covers nothing.
pub struct Toast {
    session: Entity<Session>,
    patience: Patience,
}

impl Toast {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            patience: Patience::default().replaced().of_a_server(),
        }
    }

    fn button(id: &'static str, label: String, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .h(dp(26.))
            .px(dp(9.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .rounded(px(5.))
            .bg(gpui::white().opacity(0.11))
            .font_weight(FontWeight::MEDIUM)
            .hover(|style| style.bg(gpui::white().opacity(0.19)))
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
            .whitespace_nowrap()
            .child(label)
    }

    /// The next step that the notice proposes.
    fn offer_button(offer: Offer, cx: &Context<Self>) -> Stateful<Div> {
        let label = match &offer {
            Offer::CloseCase(_) => t!("offer.close"),
            Offer::AlwaysForward(_) => t!("offer.always"),
            Offer::Remind(_) => t!("offer.remind"),
            Offer::Archive(_) => t!("act.archive"),
            Offer::SaveFile(..) => t!("offer.save"),
            Offer::Search(text) => {
                let short: String = text.chars().take(SHOWN_LETTERS).collect();
                t!("offer.search", text = short)
            }
        };
        Self::button("offer", label.into_owned(), cx).on_click(cx.listener(
            move |this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.take_offer(offer.clone(), cx));
            },
        ))
    }

    fn undo_button(cx: &Context<Self>) -> Stateful<Div> {
        Self::button("undo", t!("act.undo").into_owned(), cx)
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::undo);
            }))
            .child(
                div()
                    .type_note()
                    .font_weight(FontWeight::NORMAL)
                    .opacity(0.8)
                    .child(shortcut("Z")),
            )
            .relative()
            .children(target(Target::Undo, cx))
    }
}

impl Toast {
    /// The last letter, as long as it can come back. No other notice takes its
    /// place.
    fn capsule(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let palette = Palette::of(cx);
        let letter = self.session.read(cx).writing.recallable.as_ref()?;
        let words = t!("outbox.leaving", to = letter.to).into_owned();
        let id = letter.id;
        let back = Self::button("take-back", t!("outbox.take_back").into_owned(), cx).on_click(
            cx.listener(move |this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.recall(id, cx));
            }),
        );
        let capsule = notice_frame("capsule", &words, palette);
        Some(
            capsule
                .child(icon(IconName::MailOpen, dp(16.), gpui::white()))
                .child(div().min_w_0().truncate().child(words))
                .child(back),
        )
    }
}

impl Toast {
    /// What goes on for the user and stands nowhere else. Everything that is
    /// over has something to say first.
    fn under_way(&mut self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let session = self.session.read(cx);
        let is_free = session.notice.is_none() && session.writing.recallable.is_none();
        let work = session.under_way().filter(|_| is_free);
        let sign = self.patience.sign(work.is_some(), cx);
        let work = work.filter(|_| sign != Sign::None)?;
        let is_silent = work.is_silent.unwrap_or(sign == Sign::Silent);
        let (mut words, mark) = (work.words, Working::new("under-way-mark", ""));
        // That time passed says nothing about a large letter that is going out.
        if work.is_silent == Some(true) {
            words = not_answered(&words);
        }
        // The frame around it says the words.
        let mark = mark.silent_words();
        let mark = if is_silent { mark.standing() } else { mark };
        let frame = notice_frame("under-way", &words, Palette::of(cx)).pr(dp(12.));
        Some(
            frame
                .child(mark.on_note())
                .child(div().min_w_0().truncate().child(words)),
        )
    }
}

fn notice_frame(id: &'static str, words: &str, palette: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Status)
        .aria_label(words.to_owned())
        .occlude()
        .max_w(px(640.))
        .min_w_0()
        .min_h(dp(32.))
        .mr(dp(8.))
        .pl(dp(12.))
        .pr(dp(4.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .rounded(px(7.))
        .bg(palette.note)
        .text_color(gpui::white())
        .type_body()
}

impl Render for Toast {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let notice = self.session.read(cx).notice.clone();
        let capsule = self.capsule(cx);
        let under_way = self.under_way(cx);
        let line = div().min_w_0().flex().items_center().children(capsule);
        let line = line.children(under_way);
        line.children(notice.map(|notice| {
            let is_short = notice.text.chars().count() <= SHORT;
            let fault = notice
                .is_error
                .then(|| icon(IconName::Alert, dp(16.), palette.desk_signal));
            notice_frame("toast", &notice.text, palette)
                // An error of a server may be longer than two lines.
                .when(notice.is_error, |this| {
                    this.tooltip(Tooltip::of(notice.text.clone(), None))
                })
                .children(fault)
                .child(
                    div()
                        // The buttons beside it must not break its words.
                        .min_w(dp(if is_short { 0. } else { SHORT_ROOM }))
                        .when(is_short, |this| this.flex_none().whitespace_nowrap())
                        // Two lines fit into the title bar.
                        .when(notice.text.chars().count() > 70, TypeScale::type_note)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(notice.text.clone()),
                )
                .children(notice.offer.map(|offer| Self::offer_button(offer, cx)))
                .when(notice.can_undo, |this| this.child(Self::undo_button(cx)))
                .child(
                    IconButton::new("dismiss-notice", IconName::Close, t!("action.close"))
                        .on_desk()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.session.update(cx, Session::dismiss_notice);
                        })),
                )
        }))
    }
}
