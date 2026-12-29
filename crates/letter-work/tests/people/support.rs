//! Invented letters.

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{AccountId, Address, MessageContent};
use letter_mail::{Correspondence, People, Person};
use letter_work::WorkStore;

pub struct Letters {
    pub book: WorkStore,
}

impl Letters {
    pub fn new() -> Self {
        Self {
            book: WorkStore::in_memory().expect("store"),
        }
    }

    pub fn learn(&self, content: &MessageContent, account: &str, is_outgoing: bool, at: i64) {
        let letter = Correspondence {
            account: &AccountId::from_address(account),
            content,
            is_outgoing,
            at: day(at),
        };
        self.book.learn(&letter).expect("learned");
    }

    /// `other` as `Name <address>`.
    pub fn from(&self, other: &str, at: i64) {
        self.learn(&received(other), "me@firm.example", false, at);
    }

    pub fn received(&self, sender: Address, at: i64) {
        let content = MessageContent {
            from: vec![sender],
            ..MessageContent::default()
        };
        self.learn(&content, "me@firm.example", false, at);
    }

    pub fn to(&self, other: &str, at: i64) {
        self.to_by("me@firm.example", other, at);
    }

    pub fn to_by(&self, account: &str, other: &str, at: i64) {
        let content = MessageContent {
            from: vec![Address::new("", account)],
            to: Address::parse_list(other),
            ..MessageContent::default()
        };
        self.learn(&content, account, true, at);
    }

    /// The addresses offered for a draft of the usual account.
    pub fn offered(&self, typed: &str) -> Vec<String> {
        self.offered_to("me@firm.example", typed)
    }

    pub fn offered_to(&self, account: &str, typed: &str) -> Vec<String> {
        self.book
            .complete(typed, &AccountId::from_address(account), 10)
            .expect("completed")
            .into_iter()
            .map(|offer| offer.address.email)
            .collect()
    }

    pub fn who(&self, email: &str) -> Person {
        let person = self.book.person_of(email).expect("read");
        person.expect("a known address")
    }
}

pub fn received(from: &str) -> MessageContent {
    MessageContent {
        from: Address::parse_list(from),
        to: vec![Address::new("", "me@firm.example")],
        ..MessageContent::default()
    }
}

pub fn day(days: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-01-02T08:00:00Z".parse().expect("date");
    start + TimeDelta::days(days)
}

pub fn emails(person: &Person) -> Vec<&str> {
    let addresses = person.addresses.iter();
    addresses.map(|address| address.email.as_str()).collect()
}
