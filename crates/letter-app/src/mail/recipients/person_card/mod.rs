//! What the address book says about somebody, and how to put it right: another
//! name, two entries that are one person, an address that is somebody else's.

mod view;

use gpui::{Context, Entity, EventEmitter, Focusable, Window, prelude::*};
use letter_attention::PortError;
use letter_mail::{Address, People, Person, PersonId, Suggestion};
use letter_work::WorkStore;
use rust_i18n::t;

use crate::{
    session::Session,
    shared::ui::{TextField, TextFieldEvent},
};

/// Of the people that another entry can be joined with.
const OFFERED: usize = 4;

pub enum CardEvent {
    Renamed(String),
    /// Not a recipient any more.
    Removed,
    Closed,
}

pub struct PersonCard {
    session: Entity<Session>,
    address: Address,
    /// `None` until it is read, and for an address that nobody wrote to yet.
    person: Option<Person>,
    name: Entity<TextField>,
    other: Entity<TextField>,
    others: Vec<Suggestion>,
}

impl EventEmitter<CardEvent> for PersonCard {}

impl PersonCard {
    pub fn new(
        session: Entity<Session>,
        address: Address,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = address.name.clone();
        let name = cx.new(|cx| TextField::new(t!("recipients.name"), cx).with_text(&name));
        let other = cx.new(|cx| TextField::new(t!("recipients.same_as"), cx));
        cx.subscribe(&other, |this, _, _: &TextFieldEvent, cx| this.look_up(cx))
            .detach();
        window.focus(&name.focus_handle(cx), cx);
        let this = Self {
            session,
            address,
            person: None,
            name,
            other,
            others: Vec::new(),
        };
        this.read(cx);
        this
    }

    fn read(&self, cx: &mut Context<Self>) {
        let (work, email) = (self.work(cx), self.address.email.clone());
        let reading = cx.background_spawn(async move { work.person_of(&email) });
        cx.spawn(async move |this, cx| {
            let person = reading.await;
            this.update(cx, |this, cx| {
                match person {
                    Ok(person) => this.person = person,
                    Err(error) => this.session.update(cx, |session, _| session.report(error)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn work(&self, cx: &Context<Self>) -> std::sync::Arc<WorkStore> {
        self.session.read(cx).services.work.clone()
    }

    fn look_up(&mut self, cx: &mut Context<Self>) {
        let typed = self.other.read(cx).text().trim().to_owned();
        let session = self.session.read(cx);
        let account = session.accounts.first().map(|account| account.id.clone());
        let (Some(account), Some(own)) = (account, self.person.as_ref().map(|it| it.id)) else {
            return;
        };
        let work = self.work(cx);
        let search = cx.background_spawn(async move {
            if typed.is_empty() {
                return Ok(Vec::new());
            }
            work.complete(&typed, &account, OFFERED * 2)
        });
        cx.spawn(async move |this, cx| {
            let mut found = search.await.unwrap_or_default();
            found.retain(|it| it.person != own);
            found.truncate(OFFERED);
            this.update(cx, |this, cx| {
                this.others = found;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Changes the address book, says so, and keeps the way back.
    fn change<T: Send + 'static>(
        &self,
        words: String,
        change: impl FnOnce(&WorkStore) -> Result<T, PortError> + Send + 'static,
        back: impl FnOnce(&WorkStore, T) -> Result<(), PortError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let work = self.work(cx);
        let card = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            let changed = work.clone();
            session.write_down(
                move |_| Ok(change(&changed)?),
                cx,
                move |session, done, cx| {
                    let Some(done) = done else {
                        return;
                    };
                    session.inform_undoable(words, cx, move |session, cx| {
                        let work = move |_: &_| Ok(back(&work, done)?);
                        session.write_down(work, cx, |session, done, cx| {
                            if done.is_some() {
                                session.inform(t!("recipients.as_before"), cx);
                            }
                        });
                    });
                    // The card reads the session, which is taken here.
                    cx.defer(move |cx| {
                        card.update(cx, |card, cx| card.read(cx)).ok();
                    });
                },
            );
        });
    }

    fn rename(&self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().trim().to_owned();
        if let Some(person) = &self.person {
            let (id, before, to) = (person.id, person.name.clone(), name.clone());
            let words = t!(
                "recipients.renamed",
                address = self.address.email,
                name = name
            );
            self.change(
                words.into_owned(),
                move |work| work.rename(id, &to),
                move |work, ()| work.rename(id, &before),
                cx,
            );
        }
        cx.emit(CardEvent::Renamed(name));
        cx.emit(CardEvent::Closed);
    }

    fn merge(&mut self, into: PersonId, other: &Suggestion, cx: &mut Context<Self>) {
        let (id, name) = (other.person, other.address.display_name().to_owned());
        let own = self.address.display_name();
        let words = t!("recipients.merged", name = own, other = name);
        self.others.clear();
        self.change(
            words.into_owned(),
            move |work| work.merge(into, id),
            move |work, ()| work.undo_merge(into, id),
            cx,
        );
        self.other.update(cx, |field, cx| field.set_text("", cx));
    }

    fn merge_first(&mut self, cx: &mut Context<Self>) {
        let person = self.person.as_ref().map(|person| person.id);
        if let Some((into, other)) = person.zip(self.others.first().cloned()) {
            self.merge(into, &other, cx);
        }
    }

    fn separate(&self, from: PersonId, email: String, cx: &mut Context<Self>) {
        let words = t!("recipients.separated", address = email);
        self.change(
            words.into_owned(),
            move |work| work.separate(&email),
            move |work, alone| work.merge(from, alone),
            cx,
        );
    }

    fn forget(&self, cx: &mut Context<Self>) {
        let (gone, back) = (self.address.clone(), self.address.clone());
        let words = t!("recipients.forgotten", address = gone.email);
        self.change(
            words.into_owned(),
            move |work| work.forget(&gone),
            move |work, ()| work.remember(&back),
            cx,
        );
        cx.emit(CardEvent::Closed);
    }
}
