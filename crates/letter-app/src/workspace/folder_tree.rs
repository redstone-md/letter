use gpui::{AnyElement, App, ClickEvent, Context, Div, Window, div, prelude::*, px};
use letter_accounts::{Account, AccountId};
use letter_mail::{AccountState, FailureKind, FolderRole, MailScope};
use rust_i18n::t;

use super::{
    nav_row::{NavRow, RowKind, STAMP, Trailing},
    sidebar::Sidebar,
};
use crate::{
    accounts::{account_stamp, short_address},
    mail::composer::DRAFTS,
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{IconButton, IconName, TypeScale, dp, inner_ring},
    },
};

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

impl Sidebar {
    /// The heading above the tree, which opens the page of the accounts.
    pub(super) fn accounts_head(&self, is_rail: bool, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let page = self.session.read(cx).page;
        let show = |page| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.session
                    .update(cx, |session, cx| session.show(page, cx));
            })
        };
        let add = IconButton::new("add-account", IconName::Plus, t!("rail.add"))
            .on_desk()
            .active(page == Page::AddAccount)
            .on_click(show(Page::AddAccount));
        let head = div().flex().flex_none().items_center().pt(dp(10.));
        if is_rail {
            return head.justify_center().child(add);
        }
        head.pb(dp(2.))
            .child(
                div()
                    .id("accounts")
                    .role(gpui::Role::Button)
                    .flex_1()
                    .px(dp(10.))
                    .py(dp(4.))
                    .rounded(px(6.))
                    .type_note()
                    .text_color(if page == Page::Accounts {
                        palette.desk_text
                    } else {
                        palette.desk_muted
                    })
                    .hover(|style| style.text_color(palette.desk_text))
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
                    .on_click(show(Page::Accounts))
                    .child(t!("view.accounts").into_owned()),
            )
            .child(add)
    }

    fn open(&self, scope: MailScope) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let session = self.session.clone();
        move |_, _, cx| {
            session.update(cx, |session, cx| session.open_scope(scope.clone(), cx));
        }
    }

    /// All accounts together, then each with its folders. In the messenger the
    /// accounts only narrow the list, because people have no folders.
    pub(super) fn tree(&self, is_rail: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let session = self.session.read(cx);
        let mut rows = Vec::new();
        if session.accounts.len() > 1 {
            self.group(&mut rows, None, is_rail, cx);
        }
        for account in &session.accounts {
            self.group(&mut rows, Some(account), is_rail, cx);
        }
        rows
    }

    fn group(
        &self,
        rows: &mut Vec<AnyElement>,
        account: Option<&Account>,
        is_rail: bool,
        cx: &Context<Self>,
    ) {
        let session = self.session.read(cx);
        let id = account.map(|account| account.id.clone());
        let has_folders = !session.is_messenger() && !is_rail;
        let is_open = has_folders && self.is_unfolded(id.as_ref(), session);
        let inbox = MailScope::Role {
            account: id.clone(),
            role: FolderRole::Inbox,
        };
        let shows_group = session.shows_mail() && session.mail.account_filter == id;
        let is_current = shows_group && !is_open && !session.is_at_place();
        let name = account.map_or_else(
            || t!("tree.all").into_owned(),
            |account| short_address(account, &session.accounts),
        );
        let key = account.map_or("", |account| account.address.as_str());
        let mut row = NavRow::new(
            gpui::SharedString::from(format!("account {key}")),
            RowKind::Account,
            IconName::Mailboxes,
            name,
            self.open(inbox),
        )
        .current(is_current)
        .rail(is_rail);
        if let Some(account) = account {
            row = row
                .full(account.address.clone())
                .trailing(lost(session, &account.id));
        }
        if let Some(stamp) = id.as_ref().and_then(|id| account_stamp(session, id, STAMP)) {
            row = row.mark(stamp);
        }
        if has_folders {
            let id = id.clone();
            row = row.disclosure(
                is_open,
                cx.listener(move |this, _, _, cx| this.fold(id.clone(), !is_open, cx)),
            );
        }
        rows.push(row.into_any_element());
        if is_open {
            self.folders(rows, id.as_ref(), cx);
        }
    }

    /// Every unfinished letter, also those that no server has.
    fn drafts_row(&self, label: String, session: &Session) -> NavRow {
        let page = Page::Area(DRAFTS);
        let count = session.unfinished_letters() as u64;
        let entity = self.session.clone();
        let icon = role_icon(FolderRole::Drafts);
        NavRow::new("drafts", RowKind::Folder, icon, label, move |_, _, cx| {
            entity.update(cx, |session, cx| session.go_to(page, cx));
        })
        .current(session.page == page)
        .trailing(match count {
            0 => Trailing::Nothing,
            count => Trailing::Count(count),
        })
    }

    fn folders(&self, rows: &mut Vec<AnyElement>, account: Option<&AccountId>, cx: &Context<Self>) {
        let session = self.session.read(cx);
        let key = account.map_or("", AccountId::as_str);
        let row = |name: String, symbol, label: String, scope: MailScope| {
            let is_current =
                session.shows_mail() && !session.is_search() && session.mail.scope == scope;
            let id = gpui::SharedString::from(format!("folder {key} {name}"));
            NavRow::new(id, RowKind::Folder, symbol, label, self.open(scope)).current(is_current)
        };
        for role in FolderRole::STANDARD {
            let label = t!(format!("folder.{}", role.as_str())).into_owned();
            let account = account.cloned();
            let scope = match role {
                // Spam of the server and of this program is one list.
                FolderRole::Spam => MailScope::Spam { account },
                role => MailScope::Role { account, role },
            };
            // Beside others an account shows what its server has. A single one has
            // no list of all accounts above it that would hold the rest.
            let is_all = key.is_empty() || session.accounts.len() == 1;
            let line = if role == FolderRole::Drafts && is_all {
                self.drafts_row(label, session)
            } else {
                row(role.as_str().to_owned(), role_icon(role), label, scope)
            };
            rows.push(line.into_any_element());
        }
        let own =
            session.mail.folders.iter().filter(|folder| {
                folder.role == FolderRole::Other && Some(&folder.account) == account
            });
        for folder in own {
            let line = row(
                folder.remote_name.clone(),
                IconName::Folder,
                folder.display_name.clone(),
                MailScope::Folder(folder.id),
            );
            rows.push(line.into_any_element());
        }
    }
}

/// An account says something only when its mail cannot be trusted to be here.
fn lost(session: &Session, account: &AccountId) -> Trailing {
    let state = session
        .health
        .mailbox(account)
        .filter(|_| !session.is_asked_anew(account))
        .map(|mailbox| &mailbox.state);
    match state {
        Some(AccountState::NotRead { reason, .. }) => {
            let text = match reason {
                FailureKind::PasswordRefused
                | FailureKind::NotSignedIn
                | FailureKind::AppPasswordNeeded => {
                    t!("tree.no_sign_in")
                }
                _ => t!("tree.not_read"),
            };
            Trailing::Lost(text.into_owned().into())
        }
        _ => Trailing::Nothing,
    }
}
