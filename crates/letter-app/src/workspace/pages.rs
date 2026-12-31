use gpui::{AnimationExt, AnyElement, App, Context, Window, div, prelude::*, px};

use super::{Workspace, sidebar::sidebar_width, view::SHEET_RADIUS};
use crate::{
    mail::composer,
    session::{Page, Session},
    shared::{
        motion::quick,
        palette::Palette,
        ui::{dp, float_shadow},
    },
    welcome::tour::{Target, target},
};

const BEGINNING: usize = 9;
/// Pages of areas are numbered from here.
const AREAS: usize = 100;

impl Workspace {
    pub(super) fn page(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        // The composer floats above the page it was opened from.
        let page = match session.page {
            Page::Compose => session.ground,
            page => page,
        };
        if let Page::Area(page) = page {
            let (index, view) = self.areas.page(page, &self.session, cx);
            let content = self.below_reader(div().size_full().children(view), window, cx);
            let content = div().size_full().child(content);
            return self.entrance.show(content, AREAS + index, window);
        }
        let session = self.session.read(cx);
        if let Some(beginning) = self.beginning(page, cx) {
            return self
                .entrance
                .show(div().size_full().child(beginning), BEGINNING, window);
        }
        let (index, content): (usize, _) = match page {
            Page::AddAccount => (0, self.accounts.clone().into_any_element()),
            Page::Settings => (1, self.settings.clone().into_any_element()),
            Page::Accounts => (2, self.mailboxes.clone().into_any_element()),
            Page::Now if session.first_look().is_some() => {
                (8, self.below_reader(self.first_look.clone(), window, cx))
            }
            Page::Now => (5, self.below_reader(self.now.clone(), window, cx)),
            Page::Unclear => (6, self.below_reader(self.unclear.clone(), window, cx)),
            Page::Later => (7, self.below_reader(self.later.clone(), window, cx)),
            Page::Mail | Page::Compose | Page::Area(_) if session.is_messenger() => {
                (3, self.messenger(cx))
            }
            Page::Mail | Page::Compose | Page::Area(_) => (4, self.mail(window, cx)),
        };
        self.entrance
            .show(div().size_full().child(content), index, window)
    }

    /// Moves what the user reads by one page. Below a sheet nothing moves.
    pub(super) fn turn(&self, forward: bool, window: &Window, cx: &App) {
        let session = self.session.read(cx);
        if session.attention.asking.is_some() {
            return;
        }
        let is_reading = session.page.is_ground() && session.mail.is_reading;
        if let Page::Area(page) = session.page
            && !is_reading
        {
            if let Some(shown) = self.areas.shown(page) {
                let view = shown.view.entity_id();
                shown.scrolled(cx).turn_page(forward, view, window, cx);
            }
            return;
        }
        let (smooth, view) = match session.page {
            Page::Mail if session.is_messenger() => {
                (&self.chat.read(cx).smooth, self.chat.entity_id())
            }
            _ if is_reading => (&self.reader.read(cx).smooth, self.reader.entity_id()),
            Page::Now if session.first_look().is_some() => (
                &self.first_look.read(cx).smooth,
                self.first_look.entity_id(),
            ),
            Page::Now => (&self.now.read(cx).smooth, self.now.entity_id()),
            Page::Unclear => (&self.unclear.read(cx).smooth, self.unclear.entity_id()),
            Page::Later => (&self.later.read(cx).smooth, self.later.entity_id()),
            Page::Mail => (&self.list.read(cx).smooth, self.list.entity_id()),
            Page::Settings => (&self.settings.read(cx).smooth, self.settings.entity_id()),
            Page::Accounts | Page::AddAccount | Page::Compose | Page::Area(_) => return,
        };
        smooth.turn_page(forward, view, window, cx);
    }

    fn messenger(&self, cx: &Context<Self>) -> AnyElement {
        self.beside_list(self.chat.clone().into_any_element(), cx)
    }

    fn mail(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let session = self.session.read(cx);
        if !session.is_wide() {
            return self.beside_list(self.reader.clone().into_any_element(), cx);
        }
        self.below_reader(self.list.clone(), window, cx)
    }

    /// A page that an open mail covers.
    fn below_reader(
        &self,
        page: impl IntoElement,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let session = self.session.read(cx);
        let is_reading = session.mail.is_reading;
        let reader = session.mail.selected.is_some().then(|| {
            div()
                .absolute()
                .top_0()
                .size_full()
                .occlude()
                // The sheet does not clip its corners.
                .rounded(SHEET_RADIUS)
                .bg(Palette::of(cx).surface)
                .child(self.reader.clone())
                .with_spring(
                    "reader",
                    quick(is_reading, window).from(false),
                    |reader, phase| reader.opacity(phase.interpolate_clamped(0., 1.)),
                )
        });
        div()
            .relative()
            .size_full()
            .child(page)
            .children(reader)
            .into_any_element()
    }

    fn beside_list(&self, conversation: AnyElement, cx: &Context<Self>) -> AnyElement {
        let is_cramped = self.session.read(cx).is_cramped;
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .w(dp(if is_cramped { 300. } else { 360. }))
                    .h_full()
                    .flex_none()
                    .border_r_1()
                    .border_color(Palette::of(cx).border)
                    .child(self.list.clone()),
            )
            .child(div().flex_1().h_full().min_w_0().child(conversation))
            .into_any_element()
    }

    /// The composer on a sheet, with the mail dimmed behind it.
    pub(super) fn compose_sheet(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let palette = Palette::of(cx);
        let is_open = self.composing.is_open();
        self.composing.is_mounted().then(|| {
            div()
                .id("compose-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .p(dp(24.))
                .pl(dp(sidebar_width(self.session.read(cx)) + 16.))
                .flex()
                .items_center()
                .justify_center()
                .bg(palette.scrim)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update(cx, Session::show_home);
                }))
                .children(target(Target::Cover, cx))
                .child(
                    div()
                        .id("compose-sheet")
                        .relative()
                        .w(px(840.))
                        .h(px(680.))
                        .max_w_full()
                        .max_h_full()
                        .occlude()
                        .overflow_hidden()
                        .rounded(composer::RADIUS)
                        .bg(palette.surface)
                        .shadow(float_shadow(palette))
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(self.composer.clone())
                        .with_spring(
                            "rise",
                            quick(is_open, window).from(false),
                            |sheet, phase| sheet.top(phase.interpolate(px(12.), px(0.))),
                        ),
                )
                .with_spring("dim", quick(is_open, window).from(false), |scrim, phase| {
                    scrim.opacity(phase.interpolate_clamped(0., 1.))
                })
                .into_any_element()
        })
    }
}
