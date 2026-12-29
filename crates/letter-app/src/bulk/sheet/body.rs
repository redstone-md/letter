//! The parts of the sheet from top to bottom.

use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, px};
use rust_i18n::t;

use super::PlanSheet;
use crate::{
    accounts::account_stamp,
    bulk::{asking::Asked, plan::Plan},
    shared::{
        palette::Palette,
        phrase::colon,
        plural::{grouped, plural},
        ui::{Button, Edge, IconName, TypeScale, dp, icon},
    },
};

/// Mailboxes that are named; the others are counted.
const MAILBOXES: usize = 4;
/// The window outside the lines: head, notes, answers and air around the sheet.
const AROUND: f32 = 360.;
const LEAST: f32 = 160.;

impl PlanSheet {
    pub(super) fn sheet(&self, asked: &Asked, cx: &Context<Self>) -> (String, Div) {
        let palette = Palette::of(cx);
        let title = title(asked);
        let head = div()
            .min_h(dp(56.))
            .px(dp(24.))
            .py(dp(12.))
            .flex()
            .items_center()
            .gap(dp(16.))
            .child(div().type_heading().flex_none().child(title.clone()))
            .child(div().flex_1())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.muted)
                    .child(asked.scope.clone()),
            );
        let body = match &asked.plan {
            Some(plan) => self.plan(asked, plan, cx),
            None => section(palette)
                .py(dp(24.))
                .text_color(palette.muted)
                .child(t!("bulk.looking").into_owned()),
        };
        let sheet = div()
            .flex()
            .flex_col()
            .type_body()
            .child(head)
            .child(body)
            .child(self.answers(asked, cx));
        (title, sheet)
    }

    fn plan(&self, asked: &Asked, plan: &Plan, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let numbered = || plan.lines.iter().enumerate();
        let takes = numbered().filter(|(_, line)| !line.is_guarded());
        let takes: Vec<_> = takes
            .map(|(index, line)| self.line(index, line, asked, cx))
            .collect();
        let leaves = numbered().filter(|(_, line)| line.is_guarded());
        let leaves: Vec<_> = leaves
            .map(|(index, line)| self.line(index, line, asked, cx))
            .collect();
        let kept = (!leaves.is_empty()).then(|| {
            let kept = plan.kept();
            let words = if kept > 0 {
                t!("bulk.kept", count = grouped(kept))
            } else {
                t!("bulk.kept_none")
            };
            div()
                .relative()
                .border_t_1()
                .border_color(palette.border)
                .bg(palette.raised)
                .child(
                    div()
                        .px(dp(24.))
                        .pt(dp(12.))
                        .pb(dp(4.))
                        .flex()
                        .flex_wrap()
                        .gap_x(dp(8.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(words.into_owned()),
                        )
                        .children((kept > 0).then(|| {
                            div()
                                .text_color(palette.muted)
                                .child(t!("bulk.kept_note").into_owned())
                        })),
                )
                .children(leaves)
                .child(Edge::Waits)
        });
        // Long lists scroll, and the answer stays in sight.
        let room = (self.height - AROUND).max(LEAST);
        div()
            .child(
                self.smooth.wrap_faded(
                    div()
                        .id("plan-lines")
                        .max_h(px(room))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .children(takes)
                        .children(kept),
                    palette.surface,
                ),
            )
            .children(self.mailboxes(plan, cx))
            .child(notes(asked, plan, palette))
    }

    /// Whose mail it is, and how much of each.
    fn mailboxes(&self, plan: &Plan, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let accounts = plan.accounts();
        if accounts.is_empty() {
            return None;
        }
        let hidden = accounts.len().saturating_sub(MAILBOXES);
        let shown = accounts.iter().take(MAILBOXES).map(|(id, count)| {
            let name = session.account(id);
            let name = name.map_or_else(|| id.as_str().to_owned(), |it| it.address.clone());
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(dp(8.))
                .children(account_stamp(session, id, 22.))
                .child(div().min_w_0().truncate().child(name))
                .child(div().text_color(palette.muted).child(grouped(*count)))
        });
        Some(
            section(palette)
                .py(dp(12.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(dp(20.))
                .gap_y(dp(6.))
                .children(shown)
                .when(hidden > 0, |this| {
                    let more = plural("bulk.more_mailboxes", hidden as u64);
                    this.child(div().text_color(palette.muted).child(more))
                })
                .into_any_element(),
        )
    }

    fn answers(&self, asked: &Asked, cx: &Context<Self>) -> Div {
        let count = asked.plan.as_ref().map_or(0, Plan::count);
        let label = match count {
            0 => asked.act.verb(),
            count => colon(asked.act.verb(), grouped(count)),
        };
        section(Palette::of(cx))
            .py(dp(12.))
            .flex()
            .justify_end()
            .gap(dp(8.))
            .child(
                Button::new("plan-no", t!("action.cancel"))
                    .key("Esc")
                    .on_click(cx.listener(|this, _, _, cx| this.withdraw(cx))),
            )
            .child(
                Button::new("plan-yes", label)
                    .map(|button| match asked.act.is_final() {
                        true => button.final_act(),
                        false => button.primary().key("Enter"),
                    })
                    .disabled(count == 0)
                    .on_click(cx.listener(|this, _, _, cx| this.accept(cx))),
            )
    }
}

/// `Archive: 629 of 641 mails`
fn title(asked: &Asked) -> String {
    let all = asked.ids.len() as u64;
    let verb = asked.act.verb();
    let count = match &asked.plan {
        Some(plan) if plan.count() != all => {
            let (count, all) = (grouped(plan.count()), grouped(all));
            t!("bulk.of", count = count, all = all).into_owned()
        }
        _ => plural("list.of_mail", all),
    };
    colon(verb, count)
}

/// What the servers do, what needs nothing, and how to take it back.
fn notes(asked: &Asked, plan: &Plan, palette: Palette) -> Div {
    let is_final = asked.act.is_final();
    let unmoved = [("bulk.already", plan.already), ("bulk.gone", plan.gone)]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(key, count)| div().child(plural(key, count)));
    let unread = (plan.unread() > 0).then(|| t!("bulk.unread_note").into_owned());
    let warning = is_final.then(|| icon(IconName::Alert, dp(16.), palette.signal));
    section(palette)
        .py(dp(12.))
        .flex()
        .flex_col()
        .gap(dp(4.))
        .text_color(palette.muted)
        .children(unmoved)
        .children(unread)
        .child(div().child(asked.act.effect()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(dp(8.))
                .when(is_final, |this| this.text_color(palette.signal))
                .children(warning)
                .child(div().min_w_0().child(asked.act.way_back())),
        )
}

fn section(palette: Palette) -> Div {
    div()
        .px(dp(24.))
        .border_t(px(1.))
        .border_color(palette.border)
}
