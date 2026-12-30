//! A field for people: each one stands in it as a chip, and the address book
//! completes what is typed.

mod chips;
mod offers;
mod person_card;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Task, Window, div,
    prelude::*, px,
};
use letter_accounts::AccountId;
use letter_mail::Address;

use self::person_card::{CardEvent, PersonCard};
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{
            TextField, TextFieldEvent, dp,
            text_field::{Backspace, Down, Submit, Up},
        },
    },
    workspace::FocusNext,
};

pub struct RecipientField {
    session: Entity<Session>,
    field: Entity<TextField>,
    people: Vec<Address>,
    /// Those written to from this account come first.
    account: Option<AccountId>,
    offered: Vec<Address>,
    chosen: usize,
    looking: Task<()>,
    /// The person a chip was pressed for, by its place in the field.
    card: Option<(usize, Entity<PersonCard>)>,
    leaving: Option<Subscription>,
}

/// `Submitted` is Enter in an empty field.
impl EventEmitter<TextFieldEvent> for RecipientField {}

impl RecipientField {
    pub fn new(session: Entity<Session>, label: &'static str, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new(label, cx).labelled().frameless());
        cx.subscribe(&field, |this, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Changed => this.typed(cx),
            TextFieldEvent::Submitted if this.typing(cx).is_empty() => {
                cx.emit(TextFieldEvent::Submitted);
            }
            TextFieldEvent::Submitted => this.settle(cx),
        })
        .detach();
        Self {
            session,
            field,
            people: Vec::new(),
            account: None,
            offered: Vec::new(),
            chosen: 0,
            looking: Task::ready(()),
            card: None,
            leaving: None,
        }
    }

    /// With what is typed and no chip yet.
    pub fn people(&self, cx: &App) -> Vec<Address> {
        let typed = Address::parse_list(self.field.read(cx).text());
        let mut people: Vec<_> = self.people.iter().cloned().chain(typed).collect();
        self.name_known(&mut people, cx);
        people
    }

    /// Shows other people, without telling anybody.
    pub fn show(&mut self, people: Vec<Address>, cx: &mut Context<Self>) {
        self.people = people;
        self.card = None;
        self.offered.clear();
        self.field.update(cx, |field, cx| {
            if !field.text().is_empty() {
                field.set_text("", cx);
            }
        });
        cx.notify();
    }

    pub fn set_account(&mut self, account: Option<AccountId>) {
        self.account = account;
    }

    fn typing<'a>(&self, cx: &'a App) -> &'a str {
        self.field.read(cx).text().trim()
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().to_owned();
        // A comma ends an address, and a pasted list holds several.
        if let Some(end) = text.rfind([',', ';', '\n']) {
            let (done, rest) = text.split_at(end);
            self.take_in(Address::parse_list(&done.replace('\n', ",")));
            let rest = rest[1..].trim_start().to_owned();
            // The change comes back here with what is left.
            return self.field.update(cx, |field, cx| field.set_text(&rest, cx));
        }
        self.look_up(cx);
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    /// Somebody the user wrote to has a name, also when only the address was
    /// typed. What people call themselves in mail nobody answered is no proof.
    fn name_known(&self, people: &mut [Address], cx: &App) {
        let known = &self.session.read(cx).writing.people;
        for person in people.iter_mut().filter(|person| person.name.is_empty()) {
            let mut known = known.iter().filter(|it| it.written_from.is_some());
            if let Some(known) = known.find(|it| person.is(&it.email)) {
                person.name.clone_from(&known.name);
            }
        }
    }

    fn take_in(&mut self, people: Vec<Address>) {
        for person in people {
            if !person.email.is_empty() && !self.people.iter().any(|it| it.is(&person.email)) {
                self.people.push(person);
            }
        }
    }

    /// Makes a chip of what is typed.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let typed = Address::parse_list(self.field.read(cx).text());
        if !typed.is_empty() {
            self.take_in(typed);
            self.field.update(cx, |field, cx| field.set_text("", cx));
        }
        self.offered.clear();
        cx.notify();
    }

    fn remove(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.people.len() {
            self.people.remove(index);
        }
        self.card = None;
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    /// Backspace in front of the first letter takes away the last person.
    fn erase(&mut self, cx: &mut Context<Self>) {
        if self.field.read(cx).text().is_empty() && !self.people.is_empty() {
            self.remove(self.people.len() - 1, cx);
            cx.stop_propagation();
        }
    }

    fn open_card(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(address) = self.people.get(index).cloned() else {
            return;
        };
        let session = self.session.clone();
        let card = cx.new(|cx| PersonCard::new(session, address, window, cx));
        cx.subscribe_in(
            &card,
            window,
            move |this, _, event: &CardEvent, window, cx| {
                match event {
                    CardEvent::Renamed(name) => {
                        if let Some(person) = this.people.get_mut(index) {
                            person.name.clone_from(name);
                            cx.emit(TextFieldEvent::Changed);
                        }
                    }
                    CardEvent::Removed => this.remove(index, cx),
                    CardEvent::Closed => this.card = None,
                }
                if this.card.is_none() {
                    window.focus(&this.focus_handle(cx), cx);
                }
                cx.notify();
            },
        )
        .detach();
        self.card = Some((index, card));
        cx.notify();
    }
}

impl Focusable for RecipientField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Render for RecipientField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focus = self.focus_handle(cx);
        if self.leaving.is_none() {
            self.leaving = Some(cx.on_blur(&focus, window, |this, _, cx| this.settle(cx)));
        }
        let is_here = focus.is_focused(window);
        let is_open = is_here && !self.offered.is_empty();
        let chips: Vec<_> = (0..self.people.len())
            .map(|index| self.chip(index, cx))
            .collect();
        let line = if is_here { palette.accent } else { palette.bar };
        div()
            .relative()
            .w_full()
            .capture_action(cx.listener(|this, _: &Backspace, _, cx| this.erase(cx)))
            .when(is_open, |this| {
                this.capture_action(cx.listener(|this, _: &Down, _, cx| this.step(true, cx)))
                    .capture_action(cx.listener(|this, _: &Up, _, cx| this.step(false, cx)))
                    .capture_action(cx.listener(|this, _: &Submit, _, cx| {
                        this.take(this.chosen, cx);
                        cx.stop_propagation();
                    }))
                    .capture_action(cx.listener(|this, _: &FocusNext, _, cx| {
                        this.take(this.chosen, cx);
                        cx.stop_propagation();
                    }))
            })
            .child(
                div()
                    .id("recipients")
                    .min_h(dp(32.))
                    .max_h(dp(112.))
                    .overflow_y_scroll()
                    .px(dp(4.))
                    .py(dp(3.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(dp(4.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(line)
                    .bg(palette.surface)
                    .children(chips)
                    .child(
                        div()
                            .flex_1()
                            .min_w(dp(96.))
                            .px(dp(6.))
                            .child(self.field.clone()),
                    ),
            )
            .when(is_open, |this| this.child(self.offers(cx)))
            .children(self.card.as_ref().map(|(_, card)| card.clone()))
    }
}
