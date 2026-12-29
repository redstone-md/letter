//! Which way a wish takes: the request, else a letter, else a page.

use std::sync::Arc;

use chrono::Utc;
use letter_accounts::{Account, Credentials};
use letter_core::Address;
use url::Url;

use super::{Unsubscriber, note_no_network, retry_at};
use crate::{
    application::off_thread::{off_thread, with_store},
    domain::{
        answer::AnswerTo,
        draft::Draft,
        error::MailError,
        message::{MessageId, ReadStage},
        outgoing::{NewOutgoing, OutgoingMail},
        unsubscribe::{
            Unsubscribe, UnsubscribeResult,
            offers::{UnsubscribeLetter, UnsubscribeOffers},
        },
    },
    infrastructure::{composing::MimeComposer, parsing::MimeParser, signatures::Voucher},
};

/// So often the DNS is asked again before the wish takes another way.
const DNS_ASKED: u32 = 3;

/// What is known about the request of a wish.
enum Request {
    Vouched(Url),
    /// None is offered, or nobody vouches for it.
    None,
    NotNow(String),
}

impl Unsubscriber {
    pub(super) async fn carry_out(
        &self,
        wish: &Unsubscribe,
        account: &Account,
        credentials: &Arc<Credentials>,
    ) -> Result<(), MailError> {
        let key = wish.content.message.clone();
        let copy = with_store(&self.store, move |store| Ok(store.ids_of(&key)?.pop())).await?;
        let offers = UnsubscribeOffers::of(&wish.content.marks);
        let request = match (offers.one_click, copy) {
            (Some(_), Some(copy)) => self.request_of(wish, account, credentials, copy).await,
            // The mail is gone and its signature with it.
            _ => Request::None,
        };
        match request {
            Request::Vouched(url) => return self.click(wish, url).await,
            Request::NotNow(reason) => return self.put_off(wish, reason).await,
            Request::None => {}
        }
        let letter = match offers.letter {
            Some(letter) => self.letter(letter, account, copy).await?,
            None => None,
        };
        let id = wish.id;
        if !self.log(move |log| log.begin(id)).await? {
            return Ok(());
        }
        let result = match (letter, offers.page) {
            (Some(letter), _) => self.post(letter, account).await?,
            (None, Some(page)) => UnsubscribeResult::Page(page),
            (None, None) => UnsubscribeResult::NoWay,
        };
        self.end(wish, result).await
    }

    /// The address comes from the very bytes that the signature covers, not
    /// from what was noted about the mail.
    async fn request_of(
        &self,
        wish: &Unsubscribe,
        account: &Account,
        credentials: &Arc<Credentials>,
        copy: MessageId,
    ) -> Request {
        let raw = match self.source(account, credentials, copy).await {
            Ok(raw) => raw,
            Err(
                error @ (MailError::NotOnServer
                | MailError::MessageNotFound(_)
                | MailError::FolderNotFound(_)
                | MailError::Refused(_)),
            ) => {
                tracing::debug!(%error, "a newsletter is left without its source");
                return Request::None;
            }
            Err(error) => return Request::NotNow(error.to_string()),
        };
        match self.verifier.vouch(&raw).await {
            Voucher::Signed => {
                let mail = MimeParser.parse(&raw, None, ReadStage::Complete);
                let offers = mail.map(|mail| UnsubscribeOffers::of(&mail.content.bulk));
                match offers.and_then(|offers| offers.one_click) {
                    Some(url) => Request::Vouched(url),
                    None => Request::None,
                }
            }
            Voucher::NoAnswer if wish.attempts < DNS_ASKED => {
                Request::NotNow("the DNS did not answer".into())
            }
            Voucher::NoAnswer | Voucher::Missing => Request::None,
        }
    }

    async fn source(
        &self,
        account: &Account,
        credentials: &Arc<Credentials>,
        copy: MessageId,
    ) -> Result<Vec<u8>, MailError> {
        if let Some(raw) = with_store(&self.store, move |store| store.source(copy)).await? {
            return Ok(raw);
        }
        let credential = credentials.of(account).await?;
        self.downloads.source(account, &credential, copy).await
    }

    /// In a task of its own: a request that begins is brought to its end.
    async fn click(&self, wish: &Unsubscribe, url: Url) -> Result<(), MailError> {
        let (id, retry) = (wish.id, retry_at(wish, Utc::now()));
        let (log, requests) = (self.log.clone(), self.requests.clone());
        let click = async move {
            let taken = log.clone();
            if !off_thread(move || taken.begin(id)).await?? {
                return Ok(());
            }
            let result = requests.request(url).await;
            tracing::debug!(id = id.0, "a one-click request ended");
            off_thread(move || match result {
                UnsubscribeResult::NotNow { reason } => {
                    note_no_network(log.as_ref(), id, retry, reason)
                }
                result => log.end(id, Utc::now(), &result),
            })
            .await??;
            Ok(())
        };
        tokio::spawn(click)
            .await
            .map_err(|_| MailError::Interrupted)?
    }

    /// `None` when the address in the header is none that a server takes.
    async fn letter(
        &self,
        letter: UnsubscribeLetter,
        account: &Account,
        copy: Option<MessageId>,
    ) -> Result<Option<OutgoingMail>, MailError> {
        let from = match copy {
            Some(copy) => self.receiver(account, copy).await?,
            None => None,
        };
        let draft = Draft {
            from,
            to: vec![letter.to],
            subject: letter.subject,
            body: letter.body,
            // A machine reads it, and the signature tells more than it needs.
            signature: Some(String::new()),
            ..Draft::default()
        };
        Ok(MimeComposer
            .prepare(account, &draft)
            .inspect_err(|error| tracing::debug!(%error, "no letter can leave this newsletter"))
            .ok())
    }

    /// The address of the user that is on the list.
    async fn receiver(
        &self,
        account: &Account,
        copy: MessageId,
    ) -> Result<Option<Address>, MailError> {
        let account = account.clone();
        with_store(&self.store, move |store| {
            let (mail, content) = (store.message(copy)?, store.content(copy)?);
            Ok(Draft::answer(&mail, &content, &account, AnswerTo::One).from)
        })
        .await
    }

    /// It leaves like any other letter: `PostRoom` sends it, the copy stands in
    /// Sent, and a refusal is told there.
    async fn post(
        &self,
        mail: OutgoingMail,
        account: &Account,
    ) -> Result<UnsubscribeResult, MailError> {
        let now = Utc::now();
        let entry = NewOutgoing {
            account: account.id.clone(),
            mail,
            draft: None,
            send_after: now,
            plan: None,
            follow_up: None,
            answers_case: None,
            replaces_unclear: false,
        };
        let outbox = self.outbox.clone();
        let id = off_thread(move || outbox.add(now, &entry)).await??;
        Ok(UnsubscribeResult::Written(id.0))
    }
}
