use gpui::{Context, Entity, FocusHandle, Window, div, prelude::*, px};

use super::{sidebar::Sidebar, toast::Toast};
use crate::{
    accounts::AccountForm,
    mail::{Composer, ListPane, Reader},
    messenger::ChatView,
    session::{Page, Session},
    settings::SettingsPage,
    shared::{assets::FONT_FAMILY, motion::Presence, palette::Palette},
};

pub const KEY_CONTEXT: &str = "Workspace";

pub struct Workspace {
    pub(super) session: Entity<Session>,
    pub(super) focus: FocusHandle,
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
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let font_size = self.session.read(cx).settings.appearance.font_size;
        self.actions(cx)
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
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
