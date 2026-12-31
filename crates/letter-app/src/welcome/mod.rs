//! The first minutes: the welcome, the setting up with one question per page,
//! and the tour. All of it can be left at any moment.

mod answers;
mod area;
mod choices;
mod choosing;
mod found;
mod frame;
mod guide;
mod intro;
mod joined;
mod keys;
mod left_behind;
mod moving;
mod moving_browser;
mod opening;
mod opening_choices;
mod opening_sheet;
mod refused;
mod scene;
mod side;
pub mod tour;
mod ways;
mod where_from;

use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, FocusHandle, FontFeatures, Role, ScrollHandle, Window, div,
    prelude::*,
};
use letter_accounts::AccountId;
use letter_settings::SetupStep;

pub use area::{SetUpAgain, TakeTour, WelcomeArea};
pub use side::{place_of, step_name};

use self::{
    choices::Choices,
    intro::Intro,
    scene::{Place, Scene},
};
use crate::{
    accounts::{AccountForm, ImportList, Joined},
    session::{Layer, Session},
    shared::{
        assets::FONT_FAMILY,
        motion::Entrance,
        palette::Palette,
        ui::{TextField, TextFieldEvent, TypeScale},
    },
};

/// Nobody waits longer than this for the search in other mail programs. What it
/// finds later is offered where the user is by then.
const SEARCH: Duration = Duration::from_secs(2);

/// The pages of the step about mailboxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MailPage {
    /// Mailboxes of other mail programs.
    Found,
    /// How far each of them is.
    Moving,
    Where,
    /// The steps of a service beside the form.
    Guide,
    Joined,
}

/// Lies over the whole window while `Session::welcome` says so.
pub struct Welcome {
    session: Entity<Session>,
    form: Entity<AccountForm>,
    import: Entity<ImportList>,
    /// The layer itself. Enter means the main button while it has the focus.
    pub focus: FocusHandle,
    primary: FocusHandle,
    /// The tiles or the answers of a page, for the arrow keys.
    stops: [FocusHandle; 8],
    page: MailPage,
    address: Entity<TextField>,
    is_no_address: bool,
    /// The steps instead of what to check after a refusal.
    shows_steps: bool,
    /// So many refusals were seen.
    refusals: u8,
    joined: Option<AccountId>,
    /// A password is typed for a mailbox of the list.
    is_from_list: bool,
    has_moved: bool,
    choices: Choices,
    lists_languages: bool,
    /// The languages of the open list, for the arrow keys.
    language_stops: Vec<FocusHandle>,
    /// Something was typed or stepped to, and it has to be in sight.
    wants_sight: bool,
    intro: Intro,
    /// The size of the window with the last picture of the opening.
    opened_at: Option<(f32, f32)>,
    scene: Entity<Scene>,
    corner: Entity<Scene>,
    shown: Option<Layer>,
    /// The page is new: the keyboard goes to its first field.
    is_arriving: bool,
    entrance: Entrance,
    scroll: ScrollHandle,
}

impl Welcome {
    pub fn new(
        session: Entity<Session>,
        form: Entity<AccountForm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let import = form.read(cx).import().clone();
        cx.observe(&session, Self::follow_session).detach();
        cx.observe(&form, |_, _, cx| cx.notify()).detach();
        cx.observe(&import, Self::follow_search).detach();
        cx.subscribe(&form, |this, _, Joined(id), cx| this.arrive_with(id, cx))
            .detach();
        let address = cx.new(|cx| TextField::new("welcome.where.address", cx).labelled());
        address.update(cx, |field, _| field.set_framed(false));
        cx.subscribe_in(&address, window, |this, _, event, window, cx| match event {
            TextFieldEvent::Submitted => this.find_service(window, cx),
            TextFieldEvent::Changed => {
                this.is_no_address = false;
                cx.notify();
            }
        })
        .detach();
        let choices = Choices::new(cx);
        cx.observe(&choices.day, |_, _, cx| cx.notify()).detach();
        Self::end_intro_with_keys(window, cx);
        let place = Place {
            center: 60.,
            scale: 0.74,
            foot: 20.,
            flags: None,
        };
        let mut welcome = Self {
            import,
            form,
            focus: cx.focus_handle(),
            primary: cx.focus_handle().tab_stop(true),
            stops: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            page: MailPage::Where,
            address,
            is_no_address: false,
            shows_steps: false,
            refusals: 0,
            joined: None,
            is_from_list: false,
            has_moved: false,
            choices,
            lists_languages: false,
            language_stops: Vec::new(),
            wants_sight: false,
            intro: Intro::default(),
            opened_at: None,
            scene: cx.new(|_| Scene::new(place)),
            corner: cx.new(|_| Scene::new(place)),
            shown: None,
            is_arriving: false,
            entrance: Entrance::default(),
            scroll: ScrollHandle::new(),
            session: session.clone(),
        };
        welcome.follow_session(session, cx);
        welcome
    }

    pub fn is_up(&self, cx: &gpui::App) -> bool {
        self.session.read(cx).welcome.layer.is_some()
    }

    /// A new layer begins with its first page.
    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let layer = session.read(cx).welcome.layer;
        if self.shown == layer {
            return cx.notify();
        }
        let came_back = self.shown == Some(Layer::Setup(SetupStep::Start));
        self.shown = layer;
        self.intro.arrive();
        self.lists_languages = false;
        match layer {
            Some(Layer::Setup(SetupStep::Mail)) => self.begin_mail(came_back, cx),
            Some(Layer::Setup(step)) => self.choices.fill(step, &session, cx),
            Some(Layer::Opening) => {}
            // The form belongs to its own page again.
            None => self.form.update(cx, |form, cx| form.set_card(false, cx)),
        }
        self.turn_to_top(cx);
    }

    /// The keyboard and the scroll bar start anew.
    fn turn_to_top(&mut self, cx: &mut Context<Self>) {
        self.is_arriving = true;
        self.scroll = ScrollHandle::new();
        cx.notify();
    }

    fn show_page(&mut self, page: MailPage, cx: &mut Context<Self>) {
        self.page = page;
        let is_guide = page == MailPage::Guide;
        self.form.update(cx, |form, cx| form.set_card(is_guide, cx));
        self.turn_to_top(cx);
    }

    /// The number that tells one page from the next, for its entrance.
    fn page_number(&self, layer: Layer) -> usize {
        match layer {
            Layer::Opening => 0,
            Layer::Setup(SetupStep::Mail) => 1 + self.page as usize,
            Layer::Setup(SetupStep::Start) => 10,
            Layer::Setup(SetupStep::Alerts) => 11,
            Layer::Setup(SetupStep::Watch) => 12,
        }
    }

    fn content(&mut self, layer: Layer, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let step = match layer {
            Layer::Opening => return self.opening(window, cx),
            Layer::Setup(step) => step,
        };
        let page = match (step, self.page) {
            (SetupStep::Mail, MailPage::Found) => self.found(cx),
            (SetupStep::Mail, MailPage::Moving) => self.moving(cx),
            (SetupStep::Mail, MailPage::Where) => self.where_from(window, cx),
            (SetupStep::Mail, MailPage::Guide) => self.guide(window, cx),
            (SetupStep::Mail, MailPage::Joined) => self.joined(cx),
            (SetupStep::Start, _) => self.start(cx),
            (SetupStep::Alerts, _) => self.alerts(cx),
            (SetupStep::Watch, _) => self.watch(cx),
        };
        self.frame(step, page, window, cx)
    }
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let layer = self.session.read(cx).welcome.layer;
        // A new password takes the place of the refused one.
        let refusals = self.form.read(cx).standing(cx).refusals;
        let was_refused = refusals > std::mem::replace(&mut self.refusals, refusals);
        if std::mem::take(&mut self.is_arriving) || was_refused {
            self.settle_focus(window, cx);
        } else if std::mem::take(&mut self.wants_sight) {
            self.bring_into_sight(window, cx);
        }
        let content = layer.map(|layer| self.content(layer, window, cx));
        self.listen(div().id("welcome"), cx)
            .key_context(keys::CONTEXT)
            .track_focus(&self.focus)
            .role(Role::Dialog)
            .aria_label(self.spoken_title(cx))
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(palette.desk_fill())
            .text_color(palette.text)
            .font_family(FONT_FAMILY)
            .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
            .type_body()
            .children(content)
    }
}
