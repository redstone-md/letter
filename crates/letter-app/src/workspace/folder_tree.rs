use gpui::{AnimationExt, AnyElement, Context, Window, div, prelude::*, px};
use letter_accounts::AccountId;
use letter_mail::{FolderRole, MailScope};
use rust_i18n::t;

use super::{
    nav_row::{NavRow, ROW_HEIGHT},
    sidebar::{GAP, Sidebar},
};
use crate::{
    session::Page,
    shared::{
        motion::snappy,
        ui::{IconName, Stamp},
    },
};

const STEP: f32 = ROW_HEIGHT + GAP;

/// The rows, and where the current one is.
#[derive(Default)]
pub(super) struct Rows {
    pub elements: Vec<AnyElement>,
    height: f32,
    pub current: Option<f32>,
}

impl Rows {
    fn push(&mut self, row: NavRow, is_current: bool) {
        if is_current {
            self.current = Some(self.height);
        }
        self.elements.push(row.into_any_element());
        self.height += STEP;
    }
}

impl Sidebar {
    fn role_icon(role: FolderRole) -> IconName {
        match role {
            FolderRole::Inbox => IconName::Inbox,
            FolderRole::Sent => IconName::Send,
            FolderRole::Drafts => IconName::Draft,
            FolderRole::Archive => IconName::Archive,
            FolderRole::Spam => IconName::Spam,
            FolderRole::Trash => IconName::Trash,
            FolderRole::Other => IconName::Folder,
        }
    }

    fn open(
        &self,
        scope: MailScope,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + use<> {
        let session = self.session.clone();
        move |_, _, cx| {
            session.update(cx, |session, cx| session.open_scope(scope.clone(), cx));
        }
    }

    pub(super) fn rows(&self, cx: &Context<Self>) -> Rows {
        let session = self.session.read(cx);
        let shows_mail = matches!(session.page, Page::Mail | Page::Compose);
        let is_current = |scope: &MailScope| shows_mail && *scope == session.mail.scope;
        let roles = if session.is_messenger() {
            &FolderRole::STANDARD[..1]
        } else {
            &FolderRole::STANDARD[..]
        };
        let mut rows = Rows::default();
        for role in roles.iter().copied() {
            self.section(&mut rows, role, &is_current, cx);
        }
        // Personal folders of several accounts would only be confusing.
        let own = session.mail.folders.iter().filter(|folder| {
            folder.role == FolderRole::Other
                && !session.is_messenger()
                && (session.accounts.len() == 1
                    || session.mail.account_filter.as_ref() == Some(&folder.account))
        });
        for (index, folder) in own.enumerate() {
            let scope = MailScope::Folder(folder.id);
            let current = is_current(&scope);
            let row = NavRow::new(("own-folder", index), folder.display_name.clone())
                .icon(IconName::Folder)
                .count(folder.unread)
                .current(current)
                .on_click(self.open(scope));
            rows.push(row, current);
        }
        rows
    }

    /// A role and, unfolded, the same folder of every account.
    fn section(
        &self,
        rows: &mut Rows,
        role: FolderRole,
        is_current: &impl Fn(&MailScope) -> bool,
        cx: &Context<Self>,
    ) {
        let session = self.session.read(cx);
        let accounts: &[_] = if session.accounts.len() > 1 {
            &session.accounts
        } else {
            &[]
        };
        let is_open = self.unfolded.contains(&role);
        let scope = |account: Option<AccountId>| MailScope::Role { account, role };
        let holds_current = accounts
            .iter()
            .any(|account| is_current(&scope(Some(account.id.clone()))));
        let (label, name) = if session.is_messenger() {
            (t!("sidebar.chats"), IconName::Messages)
        } else {
            (
                t!(format!("folder.{}", role.as_str())),
                Self::role_icon(role),
            )
        };
        let unread = session
            .accounts
            .iter()
            .map(|account| session.unread(&account.id, role))
            .sum();
        let current = is_current(&scope(None)) || (!is_open && holds_current);
        let mut header = NavRow::new(("role", role as usize), label.into_owned())
            .icon(name)
            .count(unread)
            .current(current)
            .on_click(self.open(scope(None)));
        if !accounts.is_empty() {
            header = header.disclosure(
                is_open,
                cx.listener(move |this, _, _, cx| {
                    if !this.unfolded.remove(&role) {
                        this.unfolded.insert(role);
                    }
                    cx.notify();
                }),
            );
        }
        rows.push(header, current);

        let first = rows.height;
        let mut nested = Vec::with_capacity(accounts.len());
        for (index, account) in accounts.iter().enumerate() {
            let scope = scope(Some(account.id.clone()));
            let current = is_current(&scope);
            if current && is_open {
                rows.current = Some(first + index as f32 * STEP);
            }
            nested.push(
                NavRow::new(("account", index), account.address.clone())
                    .mark(Stamp::new(account.address.clone(), px(20.)))
                    .count(session.unread(&account.id, role))
                    .nested()
                    .hidden(!is_open)
                    .current(current)
                    .on_click(self.open(scope)),
            );
        }
        let height = nested.len() as f32 * STEP;
        // The same spring as the marker's: both arrive together.
        rows.elements.push(
            div()
                .id(("section", role as usize))
                .flex()
                .flex_none()
                .flex_col()
                .gap(px(GAP))
                .overflow_hidden()
                .children(nested)
                .with_spring(
                    ("fold", role as usize),
                    snappy(is_open),
                    move |section, phase| {
                        let shown = phase.interpolate_clamped(0., 1.);
                        section.h(px(height * shown)).opacity(shown)
                    },
                )
                .into_any_element(),
        );
        if is_open {
            rows.height += height;
        }
    }
}
