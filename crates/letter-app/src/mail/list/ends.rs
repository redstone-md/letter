//! Lines of the list that are no messages: days, quiet mail, and what the end
//! of the list says.

use chrono::NaiveDate;
use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*};
use letter_mail::{FolderRole, MailScope};
use letter_settings::Appearance;
use rust_i18n::t;

use super::{ListPane, lines::Note, row_parts::RowStyle};
use crate::{
    attention::TextLink,
    session::{FOUND_LIMIT, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{IconName, TypeScale, dp, icon},
    },
};

impl Session {
    /// What the end of the list has to say.
    pub(super) fn end_notes(&self) -> Vec<Note> {
        let mail = &self.mail;
        if self.is_messenger() {
            return Vec::new();
        }
        let is_search = !mail.query.is_empty();
        if is_search {
            let is_cut = mail.rows.len() == FOUND_LIMIT;
            return Vec::from_iter(is_cut.then_some(Note::Cut(FOUND_LIMIT)));
        }
        let mut notes = Vec::new();
        let is_inbox = matches!(
            mail.scope,
            MailScope::Role {
                role: FolderRole::Inbox,
                ..
            }
        );
        let older = self.older_unread(mail.account_filter.as_ref());
        if is_inbox && older > 0 {
            notes.push(Note::Older(older));
        }
        notes.extend(self.history_note());
        notes
    }

    /// Without it a list that is still short would look complete.
    fn history_note(&self) -> Option<Note> {
        let filter = self.mail.account_filter.as_ref();
        let accounts = self.accounts.iter();
        let accounts = accounts.filter(|account| filter.is_none_or(|id| *id == account.id));
        let progress = accounts.filter_map(|it| self.health.mailbox(&it.id)?.progress);
        let (here, all) = progress.fold((0, 0), |(here, all), it| (here + it.read, all + it.total));
        (here < all).then_some(Note::Reading { here, all })
    }
}

impl ListPane {
    pub(super) fn note(&self, note: Note, style: RowStyle, cx: &Context<Self>) -> AnyElement {
        let line = side_line(style, cx);
        match note {
            Note::Cut(count) => {
                let count = grouped(count as u64);
                line.child(t!("list.cut_search", count = count).into_owned())
                    .into_any_element()
            }
            Note::Reading { here, all } => {
                let (here, all) = (grouped(here), grouped(all));
                line.child(t!("list.reading", here = here, all = all).into_owned())
                    .into_any_element()
            }
            Note::Older(count) => {
                let open = cx.listener(|this, _, _, cx| {
                    this.session.update(cx, |session, cx| {
                        session.open_older_unread(session.mail.account_filter.clone(), cx);
                    });
                });
                let words = t!("first_look.older_line", count = grouped(count));
                line.child(div().truncate().child(words.into_owned()))
                    .child(TextLink::new("open-older", t!("act.open"), open))
                    .into_any_element()
            }
        }
    }

    /// All quiet mail of a day in one line.
    pub(super) fn quiet_line(
        &self,
        day: NaiveDate,
        count: usize,
        style: RowStyle,
        cx: &Context<Self>,
    ) -> AnyElement {
        let is_open = self.session.read(cx).mail.rows.order().is_unfolded(day);
        let label = if is_open {
            t!("list.fold")
        } else {
            t!("list.unfold")
        };
        let toggle = cx.listener(move |this, _, _, cx| {
            this.session.update(cx, |session, cx| {
                session.mail.rows.toggle_day(day);
                cx.notify();
            });
        });
        let groups = cx.listener(|this, _, _, cx| {
            this.session
                .update(cx, |session, cx| session.show_groups(None, cx));
        });
        let id = gpui::SharedString::from(format!("quiet {day}"));
        side_line(style, cx)
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .when(style.is_wide, |this| {
                this.child(div().w(dp(22.)).flex().justify_center().child(icon(
                    IconName::Bell,
                    dp(16.),
                    Palette::of(cx).muted,
                )))
            })
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(plural("list.quiet", count as u64)),
            )
            .child(TextLink::new("quiet-groups", t!("groups.link"), groups))
            .child(TextLink::new(id, label, toggle))
            .into_any_element()
    }

    /// Shows quiet mail one by one, or a line for each day.
    pub(super) fn toggle_quiet(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.change_settings(cx, |settings| {
                let Appearance { shows_quiet, .. } = &mut settings.appearance;
                *shows_quiet = !*shows_quiet;
            });
            session.reload(cx);
        });
    }
}

fn side_line(style: RowStyle, cx: &Context<ListPane>) -> Div {
    div()
        .w_full()
        .h(dp(style.height()))
        .pl(dp(if style.is_wide { 62. } else { 28. }))
        .pr(dp(if style.is_wide { 24. } else { 12. }))
        .flex()
        .items_center()
        .gap(dp(12.))
        .text_color(Palette::of(cx).muted)
}

pub(super) fn day_line(day: NaiveDate, style: RowStyle, cx: &Context<ListPane>) -> AnyElement {
    div()
        .w_full()
        .h(dp(style.height()))
        .pl(dp(if style.is_wide { 24. } else { 16. }))
        .pb(dp(4.))
        .flex()
        .items_end()
        .border_b_1()
        .border_color(Palette::of(cx).border)
        .type_note()
        .font_weight(FontWeight::MEDIUM)
        .text_color(Palette::of(cx).ink)
        .child(DateLabel::of_day(day).day_heading())
        .into_any_element()
}
