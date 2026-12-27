use gpui::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, Window, actions, div, prelude::*, px,
};
use letter_mail::FolderRole;
use letter_settings::MailMode;
use rust_i18n::t;

use super::{rail::Rail, sidebar::Sidebar};
use crate::{
    accounts::AccountForm,
    mail::{Composer, ListPane, Reader},
    messenger::ChatView,
    session::{Page, Session},
    settings::SettingsPage,
    shared::{
        assets::FONT_FAMILY,
        palette::Palette,
        ui::{IconButton, IconName, icon},
    },
};

actions!(
    workspace,
    [
        Archive,
        Compose,
        Delete,
        Dismiss,
        FocusNext,
        FocusPrevious,
        Next,
        Previous,
        Search,
        ShowMail,
        ShowMessenger,
        ShowSettings,
        Synchronize,
    ]
);

pub const KEY_CONTEXT: &str = "Workspace";

pub struct Workspace {
    session: Entity<Session>,
    focus: FocusHandle,
    rail: Entity<Rail>,
    sidebar: Entity<Sidebar>,
    list: Entity<ListPane>,
    reader: Entity<Reader>,
    chat: Entity<ChatView>,
    composer: Entity<Composer>,
    accounts: Entity<AccountForm>,
    settings: Entity<SettingsPage>,
}

impl Workspace {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Shortcuts need a focused element, and pages come and go.
        cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx))
            .detach();
        Self {
            rail: cx.new(|cx| Rail::new(session.clone(), cx)),
            sidebar: cx.new(|cx| Sidebar::new(session.clone(), cx)),
            list: cx.new(|cx| ListPane::new(session.clone(), cx)),
            reader: cx.new(|cx| Reader::new(session.clone(), cx)),
            chat: cx.new(|cx| ChatView::new(session.clone(), cx)),
            composer: cx.new(|cx| Composer::new(session.clone(), cx)),
            accounts: cx.new(|cx| AccountForm::new(session.clone(), cx)),
            settings: cx.new(|cx| SettingsPage::new(session.clone(), cx)),
            session,
            focus,
        }
    }

    fn update(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Session, &mut Context<Session>),
    ) {
        self.session.update(cx, change);
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            session.show_home(cx);
        });
    }

    fn content(&self, cx: &Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        let border = Palette::of(cx).border;
        let conversation = if session.is_messenger() {
            self.chat.clone().into_any_element()
        } else {
            self.reader.clone().into_any_element()
        };
        match session.page {
            Page::AddAccount => self.accounts.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
            Page::Compose => self.composer.clone().into_any_element(),
            Page::Mail => div()
                .size_full()
                .flex()
                .when(!session.is_messenger(), |this| {
                    this.child(self.sidebar.clone())
                })
                .child(
                    div()
                        .w(px(340.))
                        .h_full()
                        .flex_none()
                        .border_r_1()
                        .border_color(border)
                        .child(self.list.clone()),
                )
                .child(div().flex_1().h_full().min_w_0().child(conversation))
                .into_any_element(),
        }
    }

    fn notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let notice = self.session.read(cx).notice.clone()?;
        let (name, color) = if notice.is_error {
            (IconName::Alert, palette.signal)
        } else {
            (IconName::Check, palette.accent)
        };
        Some(
            div()
                .absolute()
                .bottom_4()
                // Clear of the rail and of the fields where replies are written.
                .left(px(76.))
                .max_w(px(420.))
                .pl_3()
                .pr_1()
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(9.))
                .border_1()
                .border_color(palette.border)
                .bg(palette.surface)
                .shadow_lg()
                .child(icon(name, px(16.), color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(notice.text),
                )
                .child(
                    IconButton::new("dismiss-notice", IconName::Close, t!("action.close"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.update(cx, Session::dismiss_notice);
                        })),
                )
                .into_any_element(),
        )
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let font_size = self.session.read(cx).settings.appearance.font_size;
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(|this, _: &Compose, window, cx| {
                this.update(cx, |session, cx| session.show(Page::Compose, cx));
                this.composer
                    .update(cx, |composer, cx| composer.focus_first(window, cx));
            }))
            .on_action(cx.listener(|this, _: &ShowSettings, _, cx| {
                this.update(cx, |session, cx| session.show(Page::Settings, cx));
            }))
            .on_action(cx.listener(|this, _: &Synchronize, _, cx| {
                this.update(cx, Session::synchronize);
            }))
            .on_action(cx.listener(|this, _: &ShowMail, _, cx| {
                this.update(cx, |session, cx| session.set_mode(MailMode::Mail, cx));
            }))
            .on_action(cx.listener(|this, _: &ShowMessenger, _, cx| {
                this.update(cx, |session, cx| session.set_mode(MailMode::Messenger, cx));
            }))
            .on_action(cx.listener(|this, _: &Next, _, cx| {
                this.update(cx, |session, cx| session.step(true, cx));
            }))
            .on_action(cx.listener(|this, _: &Previous, _, cx| {
                this.update(cx, |session, cx| session.step(false, cx));
            }))
            .on_action(cx.listener(|this, _: &Archive, _, cx| {
                this.update(cx, |session, cx| {
                    session.move_selected(FolderRole::Archive, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                this.update(cx, |session, cx| {
                    session.move_selected(FolderRole::Trash, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &Search, window, cx| {
                this.update(cx, Session::show_home);
                this.list
                    .update(cx, |list, cx| list.focus_search(window, cx));
            }))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .relative()
            .size_full()
            .flex()
            .bg(palette.surface)
            .text_color(palette.text)
            .font_family(FONT_FAMILY)
            .text_size(px(font_size))
            .line_height(gpui::relative(1.4))
            .child(self.rail.clone())
            .child(div().flex_1().h_full().min_w_0().child(self.content(cx)))
            .children(self.notice(cx))
    }
}
