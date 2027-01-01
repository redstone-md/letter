use gpui::{
    AnyElement, App, Context, Entity, FontWeight, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};
use letter_mail::{Address, ListedDraft};
use rust_i18n::t;

use crate::{
    accounts::account_stamp,
    app::dispatch::is_unclear,
    areas::Scrolled,
    attention::wide_top,
    session::{
        Session,
        writing::{goes_by_itself, plan_words, planned},
    },
    shared::{
        dates::DateLabel,
        palette::Palette,
        phrase::colon,
        ui::{
            IconButton, IconName, SmoothScroll, TypeScale, Working, dp, empty_state, icon,
            inner_ring,
        },
    },
};

/// Mailboxes that are named; the others are counted.
const NAMED: usize = 3;

/// Every unfinished letter of all accounts, the one changed last first.
pub struct DraftsPage {
    session: Entity<Session>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
    cursor: Option<usize>,
}

impl DraftsPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let scroll = UniformListScrollHandle::new();
        Self {
            smooth: SmoothScroll::uniform(&scroll),
            session,
            scroll,
            cursor: None,
        }
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let cursor = session.read(cx).draft_cursor();
        if let Some(index) = cursor.filter(|_| cursor != self.cursor) {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
        self.cursor = cursor;
        cx.notify();
    }
}

fn names(people: &[Address]) -> String {
    let names = people.iter().map(Address::display_name);
    names.collect::<Vec<_>>().join(", ")
}

fn row(session: &Entity<Session>, index: usize, draft: &ListedDraft, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let state = session.read(cx);
    let is_current = state.draft_cursor() == Some(index);
    let (account, to, subject, preview) = match draft {
        ListedDraft::Here(draft) => {
            let to = names(&draft.recipients);
            (&draft.account, to, &draft.subject, &draft.preview)
        }
        ListedDraft::Elsewhere(mail, to) => {
            (&mail.account, names(to), &mail.subject, &mail.preview)
        }
    };
    let to = if to.is_empty() {
        t!("drafts.nobody").into_owned()
    } else {
        to
    };
    let subject = if subject.is_empty() {
        t!("mail.no_subject").into_owned()
    } else {
        subject.clone()
    };
    let has_files = match draft {
        ListedDraft::Here(draft) => draft.has_files,
        ListedDraft::Elsewhere(mail, _) => mail.has_attachments,
    };
    let state_words = match draft {
        ListedDraft::Here(draft) => match state.writing.letter_of(draft.id) {
            Some(letter) if planned(letter).is_some() => {
                let time = planned(letter).map(plan_words).unwrap_or_default();
                Some(t!("outbox.goes_out", time = time))
            }
            Some(letter) if goes_by_itself(letter) => Some(t!("drafts.in_outbox")),
            Some(letter) if is_unclear(letter) => Some(t!("drafts.unclear")),
            Some(_) => Some(t!("drafts.not_sent")),
            None => draft.is_only_here.then(|| t!("drafts.only_here")),
        },
        ListedDraft::Elsewhere(..) => Some(t!("drafts.elsewhere")),
    };
    let waiting = match draft {
        ListedDraft::Here(draft) => state.writing.letter_of(draft.id),
        ListedDraft::Elsewhere(..) => None,
    };
    let other_time = waiting.filter(|letter| planned(letter).is_some());
    let other_time = other_time.map(|letter| {
        let (id, session) = (letter.id, session.clone());
        IconButton::new(("other-time", index), IconName::Clock, t!("outbox.change")).on_click(
            move |_, _, cx| {
                cx.stop_propagation();
                session.update(cx, |session, cx| session.ask_time_of(id, cx));
            },
        )
    });
    let discard = match draft {
        ListedDraft::Here(draft) => {
            let (id, account, session) = (draft.id, draft.account.clone(), session.clone());
            Some(
                IconButton::new(("discard", index), IconName::Trash, t!("drafts.discard"))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        session.update(cx, |session, cx| {
                            session.discard_draft(id, account.clone(), cx);
                        });
                    }),
            )
        }
        ListedDraft::Elsewhere(..) => None,
    };
    let fetching = match draft {
        ListedDraft::Elsewhere(mail, _) if state.writing.adopting == Some(mail.id) => {
            let sign = Working::new(("adopting", index), t!("letter.loading"));
            Some(sign.silent_words().patient().of_a_server())
        }
        _ => None,
    };
    let session = session.clone();
    div()
        .id(("draft", index))
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(format!("{to}, {subject}")))
        .aria_selected(is_current)
        .w_full()
        .h(dp(44.))
        .px(dp(12.))
        .flex()
        .items_center()
        .gap(dp(12.))
        .rounded(px(7.))
        .when(is_current, |this| this.bg(palette.selected))
        .when(!is_current, |this| {
            this.hover(|style| style.bg(palette.hover))
        })
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
        .on_click(move |_, _, cx| {
            session.update(cx, |session, cx| session.open_draft_at(index, cx));
        })
        .child(div().w(dp(200.)).flex_none().truncate().child(to))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(dp(8.))
                .child(
                    div()
                        .flex_none()
                        .max_w_full()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(subject),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(palette.muted)
                        .child(preview.clone()),
                ),
        )
        .children(state_words.map(|words| {
            div()
                .flex_none()
                .type_note()
                .text_color(palette.muted)
                .child(words.into_owned())
        }))
        .children(other_time)
        .when(has_files, |this| {
            this.child(icon(IconName::Paperclip, dp(16.), palette.muted))
        })
        .children(account_stamp(state, account, 22.))
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(palette.muted)
                .child(DateLabel::new(draft.changed_at()).short()),
        )
        // Letters of other programs are thrown away there.
        .child(
            div()
                .w(dp(32.))
                .flex()
                .flex_none()
                .justify_center()
                .children(discard)
                .children(fetching),
        )
        .into_any_element()
}

impl Scrolled for DraftsPage {
    fn scrolled(&self) -> &SmoothScroll {
        &self.smooth
    }
}

/// Which mailboxes are not here with all their drafts.
fn missing_words(session: &Session) -> String {
    let named: Vec<_> = session.without_drafts().take(NAMED).collect();
    let others = session.without_drafts().count() - named.len();
    let words = colon(&t!("drafts.loading"), named.join(", "));
    match others {
        0 => words,
        _ => format!("{words}, +{others}"),
    }
}

impl Render for DraftsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let drafts = session.mail.drafts.clone();
        let is_whole = session.has_all_drafts();
        let missing = missing_words(session);
        let has_rows = !drafts.is_empty();
        let rows = if drafts.is_empty() {
            let words = if is_whole {
                t!("drafts.empty").into_owned()
            } else {
                missing.clone()
            };
            empty_state(IconName::Draft, words, cx).into_any_element()
        } else {
            let session = self.session.clone();
            let lines = uniform_list("drafts", drafts.len(), move |range, _, cx| {
                range
                    .map(|index| row(&session, index, &drafts[index], cx))
                    .collect::<Vec<_>>()
            });
            let lines = lines.track_scroll(&self.scroll).size_full();
            self.smooth
                .wrap_faded(lines, Palette::of(cx).surface)
                .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(wide_top(
                &self.session,
                t!("folder.drafts").into_owned(),
                None,
                cx,
            ))
            .when(!is_whole && has_rows, |page| {
                let note = div().flex_none().px(dp(24.)).pt(dp(12.)).type_note();
                let note = note.text_color(Palette::of(cx).muted);
                page.child(note.child(missing))
            })
            .child(div().flex_1().min_h_0().p(dp(12.)).child(rows))
    }
}
