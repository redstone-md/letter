//! The ways between the pages.

use gpui::{Context, Entity, Focusable, Window};
use letter_accounts::{Account, AccountId, MailProvider};
use letter_settings::SetupStep;

use super::{MailPage, SEARCH, Welcome};
use crate::{
    accounts::{ImportList, Move, OWN_DOMAIN, ProviderChoice},
    session::{Layer, Session},
};

/// Below this width the form stands under the steps, which must be seen first.
pub const NARROW: f32 = 960.;

impl Welcome {
    /// The step about mailboxes, from its beginning or from its end.
    pub(super) fn begin_mail(&mut self, came_back: bool, cx: &mut Context<Self>) {
        if came_back && self.has_moved {
            return self.show_page(MailPage::Moving, cx);
        }
        self.has_moved = false;
        self.is_from_list = false;
        let is_online = self.session.read(cx).services.is_online;
        if !self.import.read(cx).was_searched() && is_online {
            self.import.update(cx, ImportList::search);
        }
        let is_searching = self.import.read(cx).is_searching();
        let page = if is_searching || self.can_bring_over(cx) {
            MailPage::Found
        } else {
            MailPage::Where
        };
        if is_searching {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SEARCH).await;
                this.update(cx, |this, cx| {
                    if this.page == MailPage::Found && this.import.read(cx).is_searching() {
                        this.show_page(MailPage::Where, cx);
                    }
                })
                .ok();
            })
            .detach();
        }
        self.show_page(page, cx);
    }

    /// Whether another program knows a mailbox that is not here.
    pub(super) fn can_bring_over(&self, cx: &Context<Self>) -> bool {
        let found = self.import.read(cx).found(cx);
        found
            .iter()
            .any(|it| !matches!(it.state, Move::Known | Move::Connected))
    }

    pub(super) fn follow_search(&mut self, import: Entity<ImportList>, cx: &mut Context<Self>) {
        let is_open = self.shown == Some(Layer::Setup(SetupStep::Mail));
        let is_over = !import.read(cx).is_searching();
        let import = import.read(cx);
        let (is_reading, is_wrong) = (import.is_reading_passwords(), import.is_primary_wrong());
        match self.page {
            _ if !is_open => {}
            // Enter in the field for the primary password.
            MailPage::Found if is_reading => {
                self.has_moved = true;
                self.show_page(MailPage::Moving, cx);
            }
            MailPage::Found if is_over && !self.can_bring_over(cx) => {
                self.show_page(MailPage::Where, cx);
            }
            MailPage::Moving if is_wrong => {
                self.has_moved = false;
                self.show_page(MailPage::Found, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// The main button of the page.
    pub(super) fn proceed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.layer(cx) {
            None => {}
            Some(Layer::Opening) => self.set_up(window, cx),
            Some(Layer::Setup(SetupStep::Mail)) => match self.page {
                MailPage::Found => self.bring_over(cx),
                MailPage::Moving if self.is_moving(cx) => {}
                MailPage::Moving if self.signs_in_first(cx) => self.sign_in_moved(cx),
                MailPage::Moving => match self.first_step(cx) {
                    Some(account) => self.enter_password(&account, cx),
                    None => self.leave_mail(cx),
                },
                MailPage::Joined => self.leave_mail(cx),
                MailPage::Where => self.find_service(window, cx),
                MailPage::Guide => self.form.update(cx, |form, cx| form.submit(cx)),
            },
            Some(Layer::Setup(step)) => self.answer(step, cx),
        }
    }

    /// Escape. An answer of the server goes first, then the page.
    pub(super) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.lists_languages {
            self.lists_languages = false;
            window.focus(&self.primary, cx);
            return cx.notify();
        }
        match self.layer(cx) {
            None => {}
            Some(Layer::Opening) => {
                window.focus(&self.focus, cx);
                if !self.session.read(cx).accounts.is_empty() {
                    self.session.update(cx, Session::leave_opening);
                }
            }
            Some(Layer::Setup(SetupStep::Mail)) => self.back_in_mail(cx),
            Some(Layer::Setup(step)) => self.session.update(cx, |session, cx| {
                if let Some(before) = session.step_before(step) {
                    session.enter_setup(before, cx);
                }
            }),
        }
    }

    fn back_in_mail(&mut self, cx: &mut Context<Self>) {
        match self.page {
            MailPage::Found => self.session.update(cx, Session::show_opening),
            MailPage::Moving => {
                self.import.update(cx, ImportList::stop_moving);
                self.show_page(MailPage::Found, cx);
            }
            MailPage::Where if self.has_moved => self.show_page(MailPage::Moving, cx),
            MailPage::Where if self.can_bring_over(cx) => self.show_page(MailPage::Found, cx),
            MailPage::Where => self.session.update(cx, Session::show_opening),
            MailPage::Guide if self.hides_steps(cx) => {
                self.form.update(cx, |form, cx| form.forget_refusal(cx));
            }
            MailPage::Guide if self.is_from_list => self.show_page(MailPage::Moving, cx),
            MailPage::Guide | MailPage::Joined => self.show_page(MailPage::Where, cx),
        }
    }

    pub(super) fn bring_over(&mut self, cx: &mut Context<Self>) {
        if self.ticked(cx) == 0 {
            return;
        }
        self.has_moved = true;
        self.import.update(cx, ImportList::bring_over);
        self.show_page(MailPage::Moving, cx);
    }

    /// On to the next step, with the mailboxes that still lack a password.
    pub(super) fn leave_mail(&mut self, cx: &mut Context<Self>) {
        if self.has_moved {
            self.import.update(cx, ImportList::keep_the_rest);
        }
        self.session
            .update(cx, |session, cx| session.leave_step(SetupStep::Mail, cx));
    }

    /// "Set up later", or "Skip" for somebody who has a mailbox already.
    pub(super) fn put_off(&mut self, cx: &mut Context<Self>) {
        if self.session.read(cx).accounts.is_empty() && !self.has_moved {
            self.session.update(cx, Session::end_setup);
        } else {
            self.leave_mail(cx);
        }
    }

    /// Looks up who keeps the typed address.
    pub(super) fn find_service(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let address = self.address.read(cx).text().trim().to_owned();
        let is_address = address
            .split_once('@')
            .is_some_and(|(name, domain)| !name.is_empty() && domain.contains('.'));
        if !is_address {
            self.is_no_address = true;
            return cx.notify();
        }
        self.open_guide(ProviderChoice::of_address(&address), &address, cx);
    }

    pub(super) fn open_guide(
        &mut self,
        choice: ProviderChoice,
        address: &str,
        cx: &mut Context<Self>,
    ) {
        self.is_from_list = false;
        self.shows_steps = false;
        self.form
            .update(cx, |form, cx| form.begin(choice, address, cx));
        self.show_page(MailPage::Guide, cx);
    }

    /// For a tile. An address that was typed already is not lost with it.
    pub(super) fn choose_service(&mut self, choice: ProviderChoice, cx: &mut Context<Self>) {
        let typed = self.address.read(cx).text().trim().to_owned();
        let name = typed.split('@').next().unwrap_or_default();
        let fits = MailProvider::of_address(&typed) == choice.service() || choice == OWN_DOMAIN;
        let address = if fits && typed.contains('@') {
            typed
        } else {
            format!("{name}{}", choice.ending)
        };
        self.open_guide(choice, &address, cx);
    }

    pub(super) fn enter_password(&mut self, account: &Account, cx: &mut Context<Self>) {
        self.is_from_list = true;
        self.shows_steps = false;
        let brought = self.import.read(cx).brought(&account.id);
        self.form.update(cx, |form, cx| {
            form.begin_with(account, brought.as_ref(), cx)
        });
        self.show_page(MailPage::Guide, cx);
    }

    /// The form has connected a mailbox, here or on its own page.
    pub(super) fn arrive_with(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        self.import
            .update(cx, |import, cx| import.note_connected(id, cx));
        if self.shown != Some(Layer::Setup(SetupStep::Mail)) {
            return;
        }
        if self.is_from_list {
            return match self.next_open(cx) {
                Some(next) => self.enter_password(&next, cx),
                None => self.show_page(MailPage::Moving, cx),
            };
        }
        self.address.update(cx, |field, cx| field.set_text("", cx));
        self.joined = Some(id.clone());
        self.show_page(MailPage::Joined, cx);
    }

    /// Puts the keyboard where the page begins. Nothing scrolls before the
    /// first key.
    pub(super) fn settle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_mail = self.shown == Some(Layer::Setup(SetupStep::Mail));
        match self.page {
            _ if self.shown.is_none() => {}
            MailPage::Where if is_mail => window.focus(&self.address.focus_handle(cx), cx),
            MailPage::Guide if is_mail => {
                self.form
                    .update(cx, |form, cx| form.focus_first(window, cx));
            }
            MailPage::Found if is_mail && self.import.read(cx).asks_primary(cx) => {
                let import = self.import.read(cx);
                window.focus(&import.primary_focus(cx), cx);
            }
            MailPage::Found if is_mail => window.focus(&self.focus, cx),
            MailPage::Moving if is_mail => window.focus(&self.focus, cx),
            _ => window.focus(&self.primary, cx),
        }
    }
}
