//! Writes a new message. What is typed is kept as a draft all the time.

mod sender;
mod sheet;

pub use sheet::bind_keys;

use std::time::Duration;

use chrono::Utc;
use gpui::{Context, Entity, Focusable, Task, Window, prelude::*};
use letter_mail::{Address, Draft, KeptDraft, StoredDraft};
use rust_i18n::t;

use super::{AttachmentTray, recipients::RecipientField};
use crate::{
    session::{Page, Session, blank},
    shared::ui::{TextField, TextFieldEvent},
};

/// A pause in typing after which the draft is stored.
const PAUSE: Duration = Duration::from_secs(2);

pub struct Composer {
    session: Entity<Session>,
    /// The draft in the fields, as it was stored last.
    kept: StoredDraft,
    /// The own address the user chose; `None` follows the recipient.
    from: Option<String>,
    is_choosing_sender: bool,
    to: Entity<RecipientField>,
    cc: Entity<RecipientField>,
    has_cc: bool,
    subject: Entity<TextField>,
    body: Entity<TextField>,
    files: Entity<AttachmentTray>,
    is_open: bool,
    keeping: Task<()>,
}

impl Composer {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let recipients = |label: &str, cx: &mut Context<Self>| {
            let field =
                cx.new(|cx| RecipientField::new(session.clone(), t!(label).into_owned(), cx));
            cx.subscribe(&field, |this, _, _: &TextFieldEvent, cx| this.touch(cx))
                .detach();
            field
        };
        let to = recipients("compose.to", cx);
        let cc = recipients("compose.cc", cx);
        let subject = cx.new(|cx| TextField::new(t!("compose.subject"), cx).labelled());
        let body = cx.new(|cx| {
            TextField::new(t!("compose.body"), cx)
                .multiline(false)
                .frameless()
        });
        cx.subscribe(&subject, |this, _, _: &TextFieldEvent, cx| this.touch(cx))
            .detach();
        cx.subscribe(&body, |this, _, event: &TextFieldEvent, cx| {
            if *event == TextFieldEvent::Submitted && this.is_ready(cx) {
                return this.send(cx);
            }
            this.touch(cx);
        })
        .detach();
        let files = cx.new(|_| AttachmentTray::new(session.clone()));
        cx.observe(&files, |this, _, cx| this.touch(cx)).detach();
        Self {
            session,
            kept: blank(),
            from: None,
            is_choosing_sender: false,
            to,
            cc,
            has_cc: false,
            subject,
            body,
            files,
            is_open: false,
            keeping: Task::ready(()),
        }
    }

    pub fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        let is_begun = !self.to.read(cx).text(cx).is_empty();
        let field = if is_begun {
            self.body.focus_handle(cx)
        } else {
            self.to.focus_handle(cx)
        };
        window.focus(&field, cx);
    }

    /// Leaving the page by any way puts the draft away; another one takes its
    /// place when it is asked for.
    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let is_open = session.read(cx).page == Page::Compose;
        let next = session.update(cx, |session, _| session.writing.to_open.take());
        if self.is_open && (!is_open || next.is_some()) {
            self.keep(true, cx);
        }
        self.is_open = is_open;
        if let Some(next) = next {
            self.fill(next, cx);
        }
        cx.notify();
    }

    fn fill(&mut self, next: StoredDraft, cx: &mut Context<Self>) {
        let draft = next.draft.clone();
        self.kept = next;
        self.from = Some(draft.from).filter(|from| !from.is_empty());
        self.is_choosing_sender = false;
        self.has_cc = !draft.cc.is_empty();
        self.to
            .update(cx, |field, cx| field.set_text(&draft.to, cx));
        self.cc
            .update(cx, |field, cx| field.set_text(&draft.cc, cx));
        self.subject
            .update(cx, |field, cx| field.set_text(&draft.subject, cx));
        self.body
            .update(cx, |field, cx| field.set_text(&draft.body, cx));
        let gone = self
            .files
            .update(cx, |files, cx| files.replace(&draft.files, cx));
        if !gone.is_empty() {
            let words = t!("compose.files_gone", files = gone.join(", ")).into_owned();
            self.session
                .update(cx, |session, _| session.report(anyhow::anyhow!(words)));
        }
    }

    /// What stands in the fields now.
    fn written(&self, cx: &Context<Self>) -> KeptDraft {
        KeptDraft {
            from: self.from.clone().unwrap_or_default(),
            to: self.to.read(cx).text(cx).to_owned(),
            cc: self.cc.read(cx).text(cx).to_owned(),
            subject: self.subject.read(cx).text().to_owned(),
            body: self.body.read(cx).text().to_owned(),
            files: self.files.read(cx).paths(),
        }
    }

    fn touch(&mut self, cx: &mut Context<Self>) {
        self.keeping = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update(cx, |this, cx| {
                // The one that is on its way out goes when it is sent.
                if this.is_open && this.session.read(cx).sending.is_none() {
                    this.keep(false, cx);
                }
            })
            .ok();
        });
        cx.notify();
    }

    /// Stores what is written, if it is anything new.
    fn keep(&mut self, is_leaving: bool, cx: &mut Context<Self>) {
        self.keeping = Task::ready(());
        let written = self.written(cx);
        let known = &self.session.read(cx).writing.drafts;
        let is_known = known.iter().any(|draft| draft.id == self.kept.id);
        let is_same = is_known && written == self.kept.draft;
        if written.is_empty() {
            if is_known {
                let id = self.kept.id;
                self.session
                    .update(cx, |session, cx| session.drop_draft(id, cx));
            }
            return;
        }
        if is_same && !is_leaving {
            return;
        }
        self.kept.draft = written;
        if !is_same {
            self.kept.changed_at = Utc::now();
        }
        let draft = self.kept.clone();
        self.session.update(cx, |session, cx| {
            session.keep_draft(draft, is_leaving, cx);
        });
    }

    fn first_recipient(&self, cx: &Context<Self>) -> Option<String> {
        let to = Address::parse_list(self.to.read(cx).text(cx));
        to.first().map(|address| address.email.clone())
    }

    /// The own address that it would leave from now.
    fn sender(&self, cx: &Context<Self>) -> String {
        let session = self.session.read(cx);
        let chosen = self.from.clone();
        chosen
            .filter(|address| session.account_with(address).is_some())
            .unwrap_or_else(|| session.sender_for(self.first_recipient(cx).as_deref()))
    }

    fn is_ready(&self, cx: &Context<Self>) -> bool {
        self.trouble(cx).is_none() && self.session.read(cx).sending.is_none()
    }

    /// Why the mail cannot leave yet.
    fn trouble(&self, cx: &Context<Self>) -> Option<String> {
        let written = self.written(cx);
        let to = Address::parse_list(&written.to);
        let mut all = to.iter().cloned().chain(Address::parse_list(&written.cc));
        let broken = all.find(|address| !address.is_complete());
        if let Some(address) = broken {
            let words = t!("compose.bad_address", address = address.email);
            return Some(words.into_owned());
        }
        if to.is_empty() {
            return Some(t!("compose.needs_recipient").into_owned());
        }
        let is_blank = written.files.is_empty() && written.body.trim().is_empty();
        is_blank.then(|| t!("compose.needs_text").into_owned())
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let sender = self.sender(cx);
        // Until it is out it is a draft like any other.
        self.keep(false, cx);
        let written = self.kept.draft.clone();
        let id = self.kept.id;
        let session = self.session.read(cx);
        let Some(account) = session.account_with(&sender) else {
            return;
        };
        let from = session.account(&account).and_then(|known| {
            let is_main = known.address.eq_ignore_ascii_case(&sender);
            let own = known.addresses.iter();
            let mut own = own.filter(|own| own.pattern.matches(&sender));
            let name = own.next().map(|own| own.name.clone());
            let name = name.filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| known.name.clone());
            (!is_main).then(|| Address::new(&name, &sender))
        });
        let draft = Draft {
            from,
            to: Address::parse_list(&written.to),
            cc: Address::parse_list(&written.cc),
            subject: written.subject.trim().to_owned(),
            body: written.body,
            ..Draft::default()
        };
        let this = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.send_new(&account, draft, written.files, cx, move |session, cx| {
                session.drop_draft(id, cx);
                // Another draft may have taken its place meanwhile.
                let is_shown = this
                    .read_with(cx, |this, _| this.kept.id == id)
                    .unwrap_or_default();
                if !is_shown {
                    return;
                }
                session.writing.to_open = Some(blank());
                this.update(cx, |this, _| this.is_open = false).ok();
                if session.page == Page::Compose {
                    session.page = session.ground;
                }
            });
        });
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        self.keeping = Task::ready(());
        let mut draft = self.kept.clone();
        draft.draft = self.written(cx);
        self.is_open = false;
        self.session.update(cx, |session, cx| {
            session.writing.to_open = Some(blank());
            session.show_home(cx);
            if !draft.draft.is_empty() {
                session.delete_draft(draft, cx);
            }
        });
    }
}
