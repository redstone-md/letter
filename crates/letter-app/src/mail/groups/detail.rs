//! What the group under the cursor is made of, and what can be decided.

use chrono::TimeDelta;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, SharedString, div, prelude::*, uniform_list,
};
use letter_core::Place;
use letter_mail::MessageSummary;
use rust_i18n::t;

use super::{
    page::GroupsPage,
    state::Group,
    words::{is_every_newsletter, standing_sentence},
};
use crate::{
    accounts::account_stamp,
    app::groups::{NoticeGroup, Standing},
    attention::{TextLink, quiet_preview::MakeQuiet},
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        ui::{Button, IconName, Segmented, TypeScale, dp, icon, inner_ring},
    },
    workspace::StayVisible,
};

const ROW: f32 = 36.;
/// "Tell me if it is open longer than"; the usual limit is an hour.
const LIMITS: [(Option<i64>, &str); 4] = [
    (Some(30), "groups.limit.half_hour"),
    (None, "groups.limit.hour"),
    (Some(180), "groups.limit.three_hours"),
    (Some(1440), "groups.limit.day"),
];

impl GroupsPage {
    pub(super) fn detail(&self, cx: &mut Context<Self>) -> Option<Div> {
        let palette = Palette::of(cx);
        let group = self.group.as_ref()?;
        let state = self.session.read(cx);
        let (title, account, standing) = match group {
            Group::Notices(group) => {
                let title = format!("{}, {}", group.who, group.title);
                (title, &group.account, &group.standing)
            }
            Group::Newsletter(group) => (group.who.clone(), &group.account, &group.standing),
        };
        let stamp = account_stamp(state, account, 22.);
        let head = div()
            .px(dp(24.))
            .pt(dp(14.))
            .pb(dp(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(12.))
            .children(stamp)
            .child(div().min_w_0().truncate().type_heading().child(title))
            .child(
                div()
                    .flex_1()
                    .min_w(dp(200.))
                    .truncate()
                    .text_right()
                    .text_color(palette.muted)
                    .child(standing_sentence(standing)),
            );
        let others = match group {
            Group::Notices(group) => self.others(group, cx),
            Group::Newsletter(_) => None,
        };
        Some(
            div()
                .h(gpui::relative(0.48))
                .flex()
                .flex_none()
                .flex_col()
                .border_t_1()
                .border_color(palette.border_strong)
                .bg(palette.raised)
                .child(head)
                .child(self.mail_list(cx))
                .children(others)
                .child(self.foot(group, standing, cx)),
        )
    }

    fn mail_list(&self, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let list = div()
            .flex_1()
            .min_h_0()
            .mx(dp(24.))
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface);
        let Some(mails) = self.mails.clone() else {
            let words = t!("groups.reading_mails").into_owned();
            return list.p(dp(12.)).text_color(palette.muted).child(words);
        };
        let session = self.session.clone();
        let rows = uniform_list("group-mails", mails.len(), move |range, _, cx| {
            range
                .map(|index| mail_row(&session, &mails[index], cx))
                .collect::<Vec<_>>()
        });
        let rows = rows.track_scroll(&self.mails_scroll).size_full();
        list.child(self.mails_smooth.wrap(rows))
    }

    /// Mail of the same sender that waits for the user, so that nobody takes
    /// the group for all that this sender writes.
    fn others(&self, group: &NoticeGroup, cx: &Context<Self>) -> Option<Div> {
        let state = self.session.read(cx);
        let cases = state.attention.board.needs_me.iter();
        let mut cases = cases.filter(|case| case.party == group.party).peekable();
        cases.peek()?;
        let links = cases.take(2).filter_map(|case| {
            let id = *case.messages.last()?;
            let link = TextLink::new(
                SharedString::from(format!("other {}", case.id.0)),
                case.title.clone(),
                cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.open_message(id, cx));
                }),
            );
            Some(div().min_w_0().overflow_hidden().child(link))
        });
        Some(
            div()
                .px(dp(24.))
                .pt(dp(8.))
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(16.))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("groups.not_here").into_owned()),
                )
                .children(links),
        )
    }

    fn foot(&self, group: &Group, standing: &Standing, cx: &Context<Self>) -> Div {
        let newest = group.newest();
        let open = Button::new("group-open", t!("groups.open_newest"))
            .key("Enter")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.open_message(newest, cx));
            }));
        let limit = match group {
            Group::Notices(group) if group.stream.is_some() => Some(self.limits(group)),
            _ => None,
        };
        let visible = Button::new("group-visible", t!("act.stay_visible"))
            .key("S")
            .icon(IconName::Eye)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(StayVisible), cx));
        let quiet = Button::new("group-quiet", t!("act.quiet"))
            .key("Q")
            .icon(IconName::Bell)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(MakeQuiet), cx));
        let stop = standing.agreement().cloned().map(|agreement| {
            let (label, done) = if agreement.trial_until.is_some() {
                ("quiet.end_trial", "quiet.bar.trial_ended")
            } else {
                ("quiet.stop", "quiet.bar.stopped")
            };
            Button::new("group-stop", t!(label)).on_click(cx.listener(move |this, _, _, cx| {
                let agreement = agreement.clone();
                this.session.update(cx, |session, cx| {
                    let words = t!(done).into_owned();
                    session.stop_quiet(agreement, words, cx);
                });
            }))
        });
        let row = div()
            .px(dp(24.))
            .py(dp(12.))
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(dp(8.))
            .child(open)
            .children(limit)
            .child(div().flex_1());
        match standing {
            Standing::Undecided => row.child(visible).child(quiet),
            Standing::StaysVisible { .. } => row.child(quiet),
            // What ends the agreement about all newsletters stands above; here
            // only this one comes back.
            Standing::Quiet(agreement) if is_every_newsletter(&agreement.consent) => {
                row.child(visible)
            }
            Standing::Quiet(_) => row.children(stop),
            Standing::Trial(_) | Standing::Partly(_) => row.children(stop).child(quiet),
        }
    }

    fn limits(&self, group: &NoticeGroup) -> Div {
        let chosen = group.limit.map(|limit| limit.num_minutes());
        let chosen = LIMITS.iter().position(|(minutes, _)| *minutes == chosen);
        let names = LIMITS.iter().map(|(_, name)| t!(*name).into_owned().into());
        let (session, group) = (self.session.clone(), group.clone());
        let choice = Segmented::new(
            "group-limit",
            names.collect(),
            chosen.unwrap_or(1),
            move |index, _, cx| {
                let limit = LIMITS[index].0.map(TimeDelta::minutes);
                session.update(cx, |session, cx| session.limit_group(&group, limit, cx));
            },
        );
        div()
            .ml(dp(8.))
            .flex()
            .items_center()
            .gap(dp(8.))
            .child(t!("groups.limit.title").into_owned())
            .child(choice)
    }
}

fn mail_row(session: &Entity<Session>, mail: &MessageSummary, cx: &App) -> AnyElement {
    let palette = Palette::of(cx);
    let subject: SharedString = if mail.subject.trim().is_empty() {
        t!("mail.no_subject").into_owned().into()
    } else {
        mail.subject.clone().into()
    };
    let date = DateLabel::new(mail.arrival.at.unwrap_or(mail.sent_at));
    let (id, session) = (mail.id, session.clone());
    let is_quiet = mail.place == Place::Quiet;
    div()
        .id(("group-mail", id.0.unsigned_abs() as usize))
        .role(gpui::Role::Button)
        .aria_label(subject.clone())
        .w_full()
        .h(dp(ROW))
        .px(dp(12.))
        .flex()
        .items_center()
        .gap(dp(12.))
        .border_b_1()
        .border_color(palette.border)
        .hover(|style| style.bg(palette.hover))
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
        .on_click(move |_, _, cx| session.update(cx, |session, cx| session.open_message(id, cx)))
        .child(
            div()
                .w(dp(16.))
                .flex_none()
                .children(is_quiet.then(|| icon(IconName::Bell, dp(14.), palette.muted))),
        )
        .child(
            div()
                .flex_none()
                .max_w(gpui::relative(0.6))
                .truncate()
                .child(subject),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(palette.muted)
                .child(mail.preview.clone()),
        )
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .type_note()
                .text_color(palette.muted)
                .child(date.short()),
        )
        .into_any_element()
}
