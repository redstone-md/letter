use chrono::{DateTime, NaiveTime, TimeDelta, TimeZone, Utc};
use letter_attention::{AccountId, Address, Evidence, FoundIn, MessageKey, Receiver, SentMail};
use letter_attention::{SpamOpinion, Thread};
use letter_core::{AddressPattern, Link, MessageContent, SectionKind};
use letter_core::{Alternative, AlternativeKind, Arrival, ArrivalSource, Attachment, Section};

pub const ME: &str = "ops@me.example";
pub const HOST: &str = "abuse@host-nord.example";

/// Hours after the first day of the invented year.
pub fn hour(hours: i64) -> DateTime<Utc> {
    let start = Utc.with_ymd_and_hms(2027, 1, 4, 8, 0, 0);
    start.single().expect("a real date") + TimeDelta::hours(hours)
}

/// One invented message, described the way a test speaks about it.
#[derive(Clone)]
pub struct Mail {
    pub content: MessageContent,
    pub at: DateTime<Utc>,
    pub account: &'static str,
    pub is_outgoing: bool,
    pub answers: Option<(MessageKey, DateTime<Utc>)>,
    pub thread: Vec<MessageKey>,
    pub found_in: FoundIn,
    pub is_spam: bool,
    pub has_no_results: bool,
}

impl Mail {
    pub fn new(from: &str, at: DateTime<Utc>, subject: &str, text: &str) -> Self {
        let id = format!("{}.{}@mail.example", at.timestamp(), subject.len());
        Self {
            content: MessageContent {
                message_id: Some(id),
                from: vec![Address::new(from.split('@').next().unwrap_or(from), from)],
                to: vec![Address::new("Alex Novak", ME)],
                subject: subject.to_owned(),
                written_at: Some(at),
                alternatives: vec![Alternative::whole(AlternativeKind::Plain, text)],
                ..MessageContent::default()
            },
            at,
            account: ME,
            is_outgoing: false,
            answers: None,
            thread: Vec::new(),
            found_in: FoundIn::Inbox,
            is_spam: false,
            has_no_results: false,
        }
    }

    /// A mail of the user.
    pub fn sent(to: &str, at: DateTime<Utc>, subject: &str) -> Self {
        let mut mail = Self::new(ME, at, subject, "Hello, please see below.");
        mail.content.to = vec![Address::new("", to)];
        mail.is_outgoing = true;
        mail.found_in = FoundIn::Sent;
        mail
    }

    pub fn answering(mut self, sent: &Mail) -> Self {
        self.answers = Some((sent.key(), sent.at));
        self.thread.push(sent.key());
        self
    }

    pub fn in_thread_of(mut self, other: &Mail) -> Self {
        self.thread.push(other.key());
        self
    }

    pub fn bulk(mut self) -> Self {
        self.content.bulk.list_id = Some("news.example".into());
        self.content.bulk.unsubscribe = Some("<https://news.example/u>".into());
        self
    }

    pub fn html(mut self, text: &str) -> Self {
        let part = Alternative::whole(AlternativeKind::Html, text);
        self.content.alternatives.push(part);
        self
    }

    pub fn html_part(&mut self) -> &mut Alternative {
        self.content.alternatives.last_mut().expect("an HTML part")
    }

    pub fn link(mut self, target: &str) -> Self {
        for part in &mut self.content.alternatives {
            part.links.push(Link {
                target: target.to_owned(),
                label: "here".into(),
            });
        }
        self
    }

    /// Everything from this phrase on stands in another section.
    pub fn section_from(mut self, phrase: &str, kind: SectionKind) -> Self {
        for part in &mut self.content.alternatives {
            let start = part.text.find(phrase).expect("the phrase is in the text");
            let newest = Section {
                kind: SectionKind::Newest,
                start: 0,
                end: start,
            };
            let other = Section {
                kind,
                start,
                end: part.text.len(),
            };
            part.sections = vec![newest, other];
        }
        self
    }

    pub fn file(mut self, name: &str, media_type: &str) -> Self {
        self.content.attachments.push(Attachment {
            name: name.to_owned(),
            size: 1_000,
            media_type: media_type.to_owned(),
        });
        self
    }

    pub fn key(&self) -> MessageKey {
        MessageKey::of(AccountId::from_address(self.account), &self.content)
    }

    pub fn evidence(&self) -> Evidence {
        Evidence {
            key: self.key(),
            content: self.content.clone(),
            arrival: Arrival {
                at: Some(self.at),
                source: ArrivalSource::Received,
                is_uncertain: false,
            },
            found_in: self.found_in,
            is_outgoing: self.is_outgoing,
            receiver: Receiver {
                own_addresses: vec![AddressPattern::from(ME.to_owned())],
                forwarders: Vec::new(),
                reached_under: Vec::new(),
                imap_host: "imap.me.example".into(),
                result_servers: Vec::new(),
                has_no_results: self.has_no_results,
                time_zone: chrono_tz::Europe::Prague,
                end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a real time"),
            },
            thread: Thread {
                answers: self
                    .answers
                    .clone()
                    .map(|(key, sent_at)| SentMail { key, sent_at }),
                members: self.thread.clone(),
            },
            signatures: None,
            spam: SpamOpinion {
                is_spam: self.is_spam,
                words: vec!["bonus".into()],
                is_like_marked: false,
            },
        }
    }
}
