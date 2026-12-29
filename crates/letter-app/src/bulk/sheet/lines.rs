//! One line of a plan: its tick, its number, who wrote, and the mails.

use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px};
use letter_mail::MessageSummary;
use rust_i18n::t;

use super::PlanSheet;
use crate::{
    bulk::{
        asking::Asked,
        plan::{Group, Guard, PlanLine, Sort},
    },
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{Tick, TypeScale, dp, inner_ring},
    },
};

/// Senders that are named; the others are counted.
const NAMED: usize = 3;
/// Rows of mail that a line shows without scrolling.
const IN_VIEW: f32 = 6.;
const ROW: f32 = 32.;

impl Sort {
    fn key(self) -> &'static str {
        match self {
            Self::Takes(group) => match group {
                Group::Bulk => "bulk.group.bulk",
                Group::Quiet => "bulk.group.quiet",
                Group::Notices => "bulk.group.notices",
                Group::Money => "bulk.group.money",
                Group::Security => "bulk.group.security",
                Group::People => "bulk.group.people",
                Group::Own => "bulk.group.own",
                Group::Rest => "bulk.group.rest",
            },
            Self::Leaves(guard) => match guard {
                Guard::Case => "bulk.guard.case",
                Guard::Unread => "bulk.guard.unread",
                Guard::UnreadBulk => "bulk.guard.unread_bulk",
                Guard::Unclear => "bulk.guard.unclear",
                Guard::Later => "bulk.guard.later",
                Guard::Starred => "bulk.guard.starred",
                Guard::Known => "bulk.guard.known",
                Guard::Undecided => "bulk.guard.undecided",
            },
        }
    }
}

impl PlanSheet {
    pub(super) fn line(
        &self,
        index: usize,
        line: &PlanLine,
        asked: &Asked,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let name = SharedString::from(t!(line.sort.key()).into_owned());
        let count = grouped(line.count());
        let label = SharedString::from(format!("{name}, {count}"));
        let is_open = asked.opened == Some(line.sort);
        let is_current = index == self.line;
        let toggle = cx.listener(move |this, _: &bool, _, cx| {
            // The line below it would tick it back.
            cx.stop_propagation();
            this.toggle(index, cx);
        });
        let link = if is_open {
            t!("bulk.hide").into_owned()
        } else if line.is_guarded() {
            t!("bulk.look").into_owned()
        } else {
            plural("bulk.samples", line.count().min(3))
        };
        let link = div()
            .id(("samples", index))
            .role(gpui::Role::Button)
            .aria_label(link.clone())
            .flex_none()
            .px(dp(4.))
            .rounded(px(5.))
            .text_color(palette.accent)
            .cursor_pointer()
            .hover(|style| style.underline())
            .tab_index(0)
            .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open(index, cx);
            }))
            .child(link);
        let head = div()
            .id(("plan-line", index))
            .min_h(dp(40.))
            .px(dp(24.))
            .flex()
            .items_center()
            .gap(dp(12.))
            .when(is_current && self.is_by_key, |this| this.bg(palette.hover))
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(index, cx)))
            .child(Tick::new(("plan-tick", index), label, line.is_taken, toggle).of_row())
            .child(
                div()
                    .min_w(dp(56.))
                    .flex_none()
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(count),
            )
            .child(div().flex_none().max_w(dp(420.)).truncate().child(name))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.muted)
                    .child(names(line)),
            )
            .child(link);
        div()
            .when(!line.is_guarded(), |this| {
                this.border_t_1().border_color(palette.border)
            })
            .child(head)
            .children(is_open.then(|| mails(line, asked, palette)))
            .into_any_element()
    }
}

/// `Deals, Host Nord, Eva and 12 more`
fn names(line: &PlanLine) -> String {
    let named: Vec<_> = line
        .senders
        .iter()
        .take(NAMED)
        .map(|(name, _)| name.as_str())
        .collect();
    let named = named.join(", ");
    match line.senders.len().saturating_sub(NAMED) {
        0 => named,
        hidden => {
            let more = plural("bulk.more_senders", hidden as u64);
            format!("{named} {more}")
        }
    }
}

fn mails(line: &PlanLine, asked: &Asked, palette: Palette) -> Div {
    let block = div().pl(dp(52.)).pr(dp(24.)).pb(dp(8.));
    let Some(rows) = asked.rows.get(&line.sort) else {
        return block
            .h(dp(ROW + 8.))
            .text_color(palette.muted)
            .child(t!("bulk.looking").into_owned());
    };
    let hidden = if line.is_guarded() {
        line.count().saturating_sub(rows.len() as u64)
    } else {
        0
    };
    block
        .child(
            div()
                .id("plan-mails")
                .max_h(dp(ROW * IN_VIEW + ROW / 2.))
                .overflow_y_scroll()
                .children(rows.iter().map(|row| mail(row, palette))),
        )
        .children((hidden > 0).then(|| {
            div()
                .type_note()
                .text_color(palette.muted)
                .child(plural("bulk.more_mails", hidden))
        }))
}

fn mail(row: &MessageSummary, palette: Palette) -> Div {
    let cell = || div().min_w_0().truncate();
    let subject = if row.subject.trim().is_empty() {
        t!("mail.no_subject").into_owned()
    } else {
        row.subject.clone()
    };
    let date = row.id.listed_at().map(|at| DateLabel::new(at).short());
    div()
        .h(dp(ROW))
        .flex()
        .items_center()
        .gap(dp(12.))
        .child(
            cell()
                .w(dp(180.))
                .flex_none()
                .child(row.from.display_name().to_owned()),
        )
        .child(cell().flex_1().text_color(palette.muted).child(subject))
        .child(
            div()
                .flex_none()
                .type_note()
                .text_color(palette.muted)
                .children(date),
        )
}
