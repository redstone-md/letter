//! The first minutes: the welcome and the setting up, which lie over the whole
//! window until they are over or left.

use gpui::{Context, WindowAppearance};
use letter_accounts::AccountId;
use letter_mail::{AccountState, FailureKind};
use letter_settings::SetupStep;

use super::{Page, Session};

/// Fewer old mails than this are no question.
const WORTH_ASKING: u64 = 50;

/// The two looks between which the first picture lets choose.
pub const LIGHT: &str = "airmail";
pub const DARK: &str = "night-post";

/// What takes the place of the program in its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// The picture with the first two buttons.
    Opening,
    Setup(SetupStep),
}

/// `Session::welcome`.
#[derive(Debug, Default)]
pub struct WelcomeState {
    pub layer: Option<Layer>,
    /// The intro begins with the next picture of the opening.
    pub plays: bool,
    /// The settings page shows how Letter decides next.
    pub wants_rules: bool,
}

impl Session {
    /// Decides at the start whether somebody is new here. Whoever has a mailbox
    /// or was asked before finds the program itself.
    pub(super) fn greet(&mut self) {
        let known = &self.settings.welcome;
        let is_new = self.services.is_online
            && self.accounts.is_empty()
            && !self.presence.are_accounts_unknown
            && !known.intro
            && known.step.is_none();
        if is_new {
            self.welcome.layer = Some(Layer::Opening);
            self.welcome.plays = true;
        }
    }

    /// Begins with the look of the desktop. It is a start value: Letter does not
    /// follow the desktop later.
    pub fn take_look_of(&mut self, desktop: WindowAppearance, cx: &mut Context<Self>) {
        let is_dark = matches!(
            desktop,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        if self.welcome.plays && is_dark && self.settings.appearance.theme == LIGHT {
            self.set_theme(DARK, cx);
        }
    }

    /// The intro is over or was skipped, so it does not play again. Not noted
    /// at its beginning: after a crash there it shall be seen.
    pub fn note_intro(&mut self, cx: &mut Context<Self>) {
        self.welcome.plays = false;
        if !self.settings.welcome.intro {
            self.change_settings(cx, |settings| settings.welcome.intro = true);
        }
    }

    pub fn play_intro(&mut self, cx: &mut Context<Self>) {
        self.welcome.layer = Some(Layer::Opening);
        self.welcome.plays = true;
        cx.notify();
    }

    pub fn show_opening(&mut self, cx: &mut Context<Self>) {
        self.welcome.layer = Some(Layer::Opening);
        cx.notify();
    }

    /// The step is written on entering it, so that a closed window loses only
    /// what stands on the open page.
    pub fn enter_setup(&mut self, step: SetupStep, cx: &mut Context<Self>) {
        self.welcome.layer = Some(Layer::Setup(step));
        self.change_settings(cx, |settings| settings.welcome.step = Some(step));
        self.read_autostart(cx);
        cx.notify();
    }

    /// Asks everything again, with the answers that are in force.
    pub fn set_up_again(&mut self, cx: &mut Context<Self>) {
        self.enter_setup(SetupStep::Mail, cx);
    }

    /// Goes on after the step on screen, or to the mail after the last one.
    pub fn leave_step(&mut self, step: SetupStep, cx: &mut Context<Self>) {
        let next = self.setup_steps(step).into_iter().find(|it| *it > step);
        match next {
            Some(next) => self.enter_setup(next, cx),
            None => self.end_setup(cx),
        }
    }

    pub fn step_before(&self, step: SetupStep) -> Option<SetupStep> {
        let steps = self.setup_steps(step);
        steps.into_iter().rev().find(|it| *it < step)
    }

    /// Finished or put off: either way nobody is reminded of it any more.
    pub fn end_setup(&mut self, cx: &mut Context<Self>) {
        self.welcome.layer = None;
        self.change_settings(cx, |settings| settings.welcome.step = None);
        self.go_to(Page::Now, cx);
    }

    /// The program without the layer, which stays where it is noted.
    pub fn leave_opening(&mut self, cx: &mut Context<Self>) {
        self.welcome.layer = None;
        cx.notify();
    }

    /// Where the setting up was interrupted.
    pub fn unfinished_step(&self) -> Option<SetupStep> {
        let step = self.settings.welcome.step;
        step.filter(|_| self.welcome.layer.is_none())
    }

    /// Where it was left, or at its beginning.
    pub fn go_on_with_setup(&mut self, cx: &mut Context<Self>) {
        let step = self.settings.welcome.step.unwrap_or(SetupStep::Mail);
        self.enter_setup(step, cx);
    }

    /// "How Letter decides", which stands among the settings.
    pub fn show_rules(&mut self, cx: &mut Context<Self>) {
        self.welcome.wants_rules = true;
        self.show(Page::Settings, cx);
    }

    /// The steps there are, seen from the one on screen. Nobody is asked about
    /// old mail who has next to none.
    pub fn setup_steps(&self, current: SetupStep) -> Vec<SetupStep> {
        let has_old_mail = current == SetupStep::Start
            || self.accounts.is_empty()
            || self.is_reading_old_mail()
            || !self.health.is_everything_read()
            || self.unread_mail() >= WORTH_ASKING;
        let mut steps = vec![
            SetupStep::Mail,
            SetupStep::Start,
            SetupStep::Alerts,
            SetupStep::Watch,
        ];
        steps.retain(|step| *step != SetupStep::Start || has_old_mail);
        steps
    }

    /// Kept from another program, but nobody has given its password yet.
    pub fn lacks_sign_in(&self, id: &AccountId) -> bool {
        let mailbox = self.health.mailbox(id);
        self.unsigned.contains(id)
            || mailbox.is_some_and(|it| {
                let why = match &it.state {
                    AccountState::NotRead { reason, .. } => Some(reason),
                    _ => None,
                };
                why == Some(&FailureKind::NotSignedIn)
            })
    }

    /// Whether some mailbox is read, or is about to be.
    pub fn has_connected(&self) -> bool {
        self.accounts.iter().any(|it| !self.lacks_sign_in(&it.id))
    }

    /// Mailboxes that stand in the list and were never signed in to.
    pub fn awaiting_sign_in(&self) -> impl Iterator<Item = &letter_accounts::Account> {
        self.accounts.iter().filter(|it| self.lacks_sign_in(&it.id))
    }

    /// Opens the one mailbox that waits for its sign-in, or the list of them.
    pub fn sign_in_waiting(&mut self, cx: &mut Context<Self>) {
        let mut waiting = self.awaiting_sign_in().cloned();
        let (first, second) = (waiting.next(), waiting.next());
        drop(waiting);
        match (first, second) {
            (Some(only), None) => self.repair_account(&only, cx),
            _ => self.show(Page::Accounts, cx),
        }
    }

    /// Whether to offer the tour, once the setting up and the first look are
    /// over.
    pub(super) fn wants_word_on_tour(&self) -> bool {
        let known = &self.settings.welcome;
        !known.tour && known.step.is_none() && self.first_look().is_none()
    }

    /// The tour was taken or is not wanted.
    pub fn note_tour(&mut self, cx: &mut Context<Self>) {
        if !self.settings.welcome.tour {
            self.change_settings(cx, |settings| settings.welcome.tour = true);
        }
    }
}
