use gpui::{Context, Entity, SharedString, Window, div, prelude::*, px};
use letter_mail::{FolderRole, MailScope};
use rust_i18n::t;

use super::Compose;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconName, icon},
    },
};

struct Entry {
    scope: MailScope,
    icon: IconName,
    label: SharedString,
    unread: u32,
}

/// Folders of the chosen account, or of all accounts merged by role.
pub struct Sidebar {
    session: Entity<Session>,
}

impl Sidebar {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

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

    fn entries(session: &Session) -> Vec<Entry> {
        let filter = session.account_filter.as_ref();
        let folders = || {
            session
                .folders
                .iter()
                .filter(move |folder| filter.is_none_or(|account| account == &folder.account))
        };
        let standard = FolderRole::STANDARD.into_iter().map(|role| Entry {
            scope: MailScope::Role {
                account: session.account_filter.clone(),
                role,
            },
            icon: Self::role_icon(role),
            label: t!(format!("folder.{}", role.as_str())).into_owned().into(),
            unread: folders()
                .filter(|folder| folder.role == role)
                .map(|folder| folder.unread)
                .sum(),
        });
        // Personal folders of several accounts would only be confusing.
        let own = folders()
            .filter(|folder| filter.is_some() && folder.role == FolderRole::Other)
            .map(|folder| Entry {
                scope: MailScope::Folder(folder.id),
                icon: IconName::Folder,
                label: folder.display_name.clone().into(),
                unread: folder.unread,
            });
        standard.chain(own).collect()
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let (current, entries) = (session.scope.clone(), Self::entries(session));
        div()
            .w(px(196.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(palette.raised)
            .border_r_1()
            .border_color(palette.border)
            .child(
                Button::new("compose", t!("action.compose"))
                    .icon(IconName::Compose)
                    .primary()
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(Compose), cx);
                    }),
            )
            .child(
                div()
                    .id("folders")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(entries.into_iter().enumerate().map(|(index, entry)| {
                        let selected = entry.scope == current;
                        let color = if selected {
                            palette.accent
                        } else {
                            palette.muted
                        };
                        div()
                            .id(("folder", index))
                            .role(gpui::Role::Button)
                            .aria_label(entry.label.clone())
                            .h(px(32.))
                            .px_2()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap_2()
                            .rounded(px(7.))
                            .cursor_pointer()
                            .tab_index(0)
                            .text_size(px(13.5))
                            .when(selected, |this| this.bg(palette.selected))
                            .when(!selected, |this| {
                                this.hover(|style| style.bg(palette.hover))
                            })
                            .focus_visible(|style| style.border_2().border_color(palette.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let scope = entry.scope.clone();
                                this.session
                                    .update(cx, |session, cx| session.open_scope(scope, cx));
                            }))
                            .child(icon(entry.icon, px(16.), color))
                            .child(div().flex_1().min_w_0().truncate().child(entry.label))
                            .when(entry.unread > 0, |this| {
                                this.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(palette.muted)
                                        .child(entry.unread.to_string()),
                                )
                            })
                    })),
            )
    }
}
