use gpui::{Context, Entity, FocusHandle, Window, actions, div, prelude::*, px};
use letter_mail::FolderRole;
use letter_settings::MailMode;

use super::{sidebar::Sidebar, toast::Toast};
use crate::{
    accounts::AccountForm,
    mail::{Composer, ListPane, Reader},
    messenger::ChatView,
    session::{Page, Session},
    settings::SettingsPage,
    shared::{assets::FONT_FAMILY, motion::Presence, palette::Palette},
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
        OpenCurrent,
        Previous,
        Search,
        ShowMail,
        ShowMessenger,
        ShowSettings,
        Synchronize,
        ToggleSidebar,
    ]
);

pub const KEY_CONTEXT: &str = "Workspace";

pub struct Workspace {
    pub(super) session: Entity<Session>,
    focus: FocusHandle,
    pub(super) sidebar: Entity<Sidebar>,
    pub(super) list: Entity<ListPane>,
    pub(super) reader: Entity<Reader>,
    pub(super) chat: Entity<ChatView>,
    pub(super) composer: Entity<Composer>,
    pub(super) accounts: Entity<AccountForm>,
    pub(super) settings: Entity<SettingsPage>,
    toast: Entity<Toast>,
    pub(super) composing: Presence,
}

impl Workspace {
    pub fn new(session: Entity<Session>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |this, session, cx| {
            let is_open = session.read(cx).page == Page::Compose;
            this.composing
                .set(is_open, |workspace: &mut Self| &mut workspace.composing, cx);
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Shortcuts need a focused element, and pages come and go.
        cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx))
            .detach();
        Self {
            sidebar: cx.new(|cx| Sidebar::new(session.clone(), cx)),
            list: cx.new(|cx| ListPane::new(session.clone(), cx)),
            reader: cx.new(|cx| Reader::new(session.clone(), cx)),
            chat: cx.new(|cx| ChatView::new(session.clone(), cx)),
            composer: cx.new(|cx| Composer::new(session.clone(), cx)),
            accounts: cx.new(|cx| AccountForm::new(session.clone(), cx)),
            settings: cx.new(|cx| SettingsPage::new(session.clone(), cx)),
            toast: cx.new(|cx| Toast::new(session.clone(), cx)),
            composing: Presence::default(),
            session,
            focus,
        }
    }

    pub(super) fn update(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Session, &mut Context<Session>),
    ) {
        self.session.update(cx, change);
    }

    /// Closes whatever is on top.
    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            if session.page == Page::Mail && session.is_wide() && session.is_reading {
                session.close_reader(cx);
            } else {
                session.show_home(cx);
            }
        });
    }

    /// Enter opens the highlighted message, unless something else has focus.
    fn open_current(&mut self, _: &OpenCurrent, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        match session.cursor {
            Some(id) if self.focus.is_focused(window) && session.page == Page::Mail => {
                self.update(cx, |session, cx| session.open_message(id, cx));
            }
            _ => cx.propagate(),
        }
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
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.update(cx, Session::toggle_sidebar);
            }))
            .on_action(cx.listener(Self::open_current))
            .on_action(cx.listener(|this, _: &Next, _, cx| {
                this.update(cx, |session, cx| session.step(true, cx));
            }))
            .on_action(cx.listener(|this, _: &Previous, _, cx| {
                this.update(cx, |session, cx| session.step(false, cx));
            }))
            .on_action(cx.listener(|this, _: &Archive, _, cx| {
                this.update(cx, |session, cx| {
                    session.move_current(FolderRole::Archive, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                this.update(cx, |session, cx| {
                    session.move_current(FolderRole::Trash, cx);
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
            .child(self.sidebar.clone())
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .child(self.page(cx))
                    .child(
                        // Clear of the toolbar above and of the reply field below.
                        div()
                            .absolute()
                            .top(px(68.))
                            .right_4()
                            .child(self.toast.clone()),
                    ),
            )
            .children(self.compose_sheet(cx))
    }
}
