//! What is being fetched from a server, and for what.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui::{Context, Task};
use letter_mail::{MessageId, Received};
use rust_i18n::t;

use crate::{
    session::Session,
    shared::{patience::SILENCE, size::size},
};

/// What the user waits for. The server always sends the whole mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// The rest of a mail, or all its files.
    Whole,
    /// One of its files, by its place.
    File(usize),
    /// The mail as it came, for a place outside of Letter.
    Original,
}

/// What is written about it changes no oftener.
const LISTENING: Duration = Duration::from_millis(250);

#[derive(Debug)]
struct Download {
    /// How often it is waited for.
    waiting: usize,
    received: Received,
    /// Of `received`, when somebody looked last.
    bytes: u64,
    heard_at: Instant,
    is_silent: bool,
}

impl Download {
    /// Whether there is something else to say than before.
    fn listen(&mut self, now: Instant) -> bool {
        let before = (size(self.bytes), self.is_silent);
        let bytes = self.received.bytes();
        if bytes != self.bytes {
            (self.bytes, self.heard_at) = (bytes, now);
        }
        self.is_silent = now.saturating_duration_since(self.heard_at) >= SILENCE;
        before != (size(self.bytes), self.is_silent)
    }
}

/// How far some of them are together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fetched {
    bytes: u64,
    /// The server has said nothing for a long time.
    pub is_silent: bool,
}

impl Fetched {
    /// The size of a mail is not known before, so nothing says how much is
    /// left. Whether it is silent is said by whoever draws it.
    pub fn words(self) -> String {
        let words = t!("attachment.downloading");
        if self.bytes == 0 {
            return words.into_owned();
        }
        format!("{words} {}", size(self.bytes))
    }
}

#[derive(Debug, Default)]
pub struct Downloads {
    going: HashMap<(MessageId, Part), Download>,
    listening: Option<Task<()>>,
}

impl Downloads {
    pub fn has(&self, mail: MessageId, part: Part) -> bool {
        self.going.contains_key(&(mail, part))
    }

    /// What is fetched that will stand in the mail itself.
    pub fn of(&self, mail: MessageId) -> Option<Fetched> {
        let is_meant = |of, part| of == mail && part != Part::Original;
        // Each of them fetches the whole mail.
        self.fetched(is_meant, u64::max)
    }

    pub fn original(&self) -> Option<Fetched> {
        self.fetched(|_, part| part == Part::Original, |one, other| one + other)
    }

    fn fetched(
        &self,
        is_meant: impl Fn(MessageId, Part) -> bool,
        together: impl Fn(u64, u64) -> u64,
    ) -> Option<Fetched> {
        let all = self.going.iter();
        let meant = all.filter(|((mail, part), _)| is_meant(*mail, *part));
        let meant = meant.map(|(_, it)| Fetched {
            bytes: it.bytes,
            is_silent: it.is_silent,
        });
        meant.reduce(|one, other| Fetched {
            bytes: together(one.bytes, other.bytes),
            is_silent: one.is_silent && other.is_silent,
        })
    }

    fn end(&mut self, mail: MessageId, part: Part) {
        let Some(download) = self.going.get_mut(&(mail, part)) else {
            return;
        };
        download.waiting -= 1;
        if download.waiting == 0 {
            self.going.remove(&(mail, part));
        }
        if self.going.is_empty() {
            self.listening = None;
        }
    }
}

impl Session {
    /// Has to be told when it is over. The answer counts what comes.
    pub(in crate::session) fn begin_download(
        &mut self,
        mail: MessageId,
        part: Part,
        cx: &mut Context<Self>,
    ) -> Received {
        let now = cx.background_executor().now();
        let downloads = &mut self.mail.downloading;
        let download = downloads.going.entry((mail, part));
        let download = download.or_insert_with(|| Download {
            waiting: 0,
            received: Received::default(),
            bytes: 0,
            heard_at: now,
            is_silent: false,
        });
        download.waiting += 1;
        let received = download.received.clone();
        if downloads.listening.is_none() {
            downloads.listening = Some(Self::listen_to_downloads(cx));
        }
        cx.notify();
        received
    }

    pub(in crate::session) fn end_download(&mut self, mail: MessageId, part: Part) {
        self.mail.downloading.end(mail, part);
    }

    /// Ends with the last download, which drops it.
    fn listen_to_downloads(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LISTENING).await;
                let now = cx.background_executor().now();
                let listened = this.update(cx, |session, cx| {
                    let mut has_news = false;
                    for download in session.mail.downloading.going.values_mut() {
                        has_news |= download.listen(now);
                    }
                    if has_news {
                        cx.notify();
                    }
                });
                if listened.is_err() {
                    return;
                }
            }
        })
    }
}

#[cfg(test)]
impl Session {
    /// As if the server took its time.
    pub(crate) fn hold_file(
        &mut self,
        (mail, part): (MessageId, Part),
        is_held: bool,
        cx: &mut Context<Self>,
    ) {
        if is_held {
            self.begin_download(mail, part, cx);
        } else {
            self.end_download(mail, part);
        }
        cx.notify();
    }

    /// As if so many bytes had come for a file that is held.
    pub(crate) fn receive(&self, what: (MessageId, Part), bytes: u64) {
        self.mail.downloading.going[&what].received.add(bytes);
    }
}
