use chrono::Utc;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, SharedString, Stateful, Window, div, prelude::*, px,
};
use letter_mail::AccountState;
use rust_i18n::t;

use super::Workspace;
use crate::{
    accounts::{failure_words, reason_words},
    session::{Page, Session, attention_state::CaseRow},
    shared::{
        dates::DateLabel,
        due::Urgency,
        palette::Palette,
        phrase::colon,
        plural::plural,
        ui::{IconName, Pennant, TypeScale, dp, icon, inner_ring},
    },
};

impl Workspace {
    /// Appears only while a case is due within four hours or late, or a
    /// mailbox is not read. Nothing the user filters or searches hides it.
    pub(super) fn safety_line(&self, cx: &Context<Self>) -> Option<Div> {
        let session = self.session.read(cx);
        let parts: Vec<_> = if session.page == Page::Now && !session.mail.is_reading {
            // The page says the same, and more of it, unless the row waits.
            let new = session.unshown_cases();
            urgent_case(new, cx).into_iter().collect()
        } else {
            let cases = session.attention.fresh_cases();
            let parts = [urgent_case(cases, cx), unread_mailboxes(session, cx)];
            parts.into_iter().flatten().collect()
        };
        (!parts.is_empty()).then(|| {
            div()
                .flex()
                .items_center()
                .gap(dp(12.))
                .type_note()
                .children(parts)
        })
    }
}

fn urgent_case<'a>(
    cases: impl Iterator<Item = &'a CaseRow>,
    cx: &Context<Workspace>,
) -> Option<AnyElement> {
    let now = Utc::now();
    let mut urgent = cases.filter_map(|case| {
        let due = case.time_left(now);
        matches!(due.urgency(), Urgency::Hours | Urgency::Passed).then_some((case, due))
    });
    let (case, due) = urgent.next()?;
    let others = urgent.count() as u64;
    let mut title = case.title.clone();
    if others > 0 {
        title = format!("{title}, {}", plural("safety.more_cases", others));
    }
    let label = colon(&title, due.words());
    let open = cx.listener(|this, _, _, cx| {
        this.update(cx, |session, cx| session.go_to(Page::Now, cx));
    });
    let line = part("urgent-case", label, open, cx)
        .child(Pennant::new(due.urgency(), due.words(), 20.).on_desk())
        .child(div().truncate().child(title));
    Some(line.into_any_element())
}

fn unread_mailboxes(session: &Session, cx: &Context<Workspace>) -> Option<AnyElement> {
    let mut unread = session.accounts.iter().filter_map(|account| {
        let mailbox = session.health.mailbox(&account.id)?;
        // The first answer is on its way; nothing has failed.
        let is_first_look = mailbox.failure().is_none()
            && mailbox.last_read().is_none()
            && session.health.syncing.contains(&account.id);
        match mailbox.state {
            AccountState::NotRead { since, .. }
                if !is_first_look && !session.is_asked_anew(&account.id) =>
            {
                Some((account, since, mailbox))
            }
            _ => None,
        }
    });
    let (account, since, mailbox) = unread.next()?;
    let address = &account.address;
    let others = unread.count() as u64;
    let is_every = others + 1 == session.accounts.len() as u64;
    let common = session.health.summary().common_reason();
    let common = common.filter(|_| is_every);
    let text = if let Some(reason) = common {
        let reason = reason_words(reason, &session.accounts);
        t!("safety.none_read", reason = reason).into_owned()
    } else if others > 0 {
        plural("safety.mailboxes_not_read", others + 1)
    } else if let Some(since) = since {
        let since = DateLabel::new(since).since();
        t!("safety.not_read_since", account = address, since = since).into_owned()
    } else if let Some(reason) = failure_words(mailbox, Some(account)).into_iter().next() {
        t!(
            "safety.never_read_because",
            account = address,
            reason = reason
        )
        .into_owned()
    } else {
        t!("safety.never_read", account = address).into_owned()
    };
    let palette = Palette::of(cx);
    let open = cx.listener(|this, _, _, cx| {
        this.update(cx, |session, cx| session.show(Page::Accounts, cx));
    });
    let line = part("not-read", text.clone(), open, cx)
        .child(icon(IconName::Alert, dp(16.), palette.desk_signal))
        .child(div().truncate().child(text));
    Some(line.into_any_element())
}

fn part(
    id: &'static str,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let palette = Palette::of(cx);
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        // Otherwise a click would start to move the window.
        .occlude()
        .h(dp(28.))
        .min_w_0()
        .pl(dp(4.))
        .pr(dp(10.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .rounded(px(6.))
        .text_color(palette.desk_text)
        .hover(|style| style.bg(palette.desk_hover))
        .tab_index(0)
        .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
        .on_click(on_click)
}
