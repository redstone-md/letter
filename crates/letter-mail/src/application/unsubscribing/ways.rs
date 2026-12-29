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

/// The ways that Letter may take for a wish.
#[derive(Default)]
struct Ways {
    request: Option<Url>,
    letter: Option<UnsubscribeLetter>,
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
        let (own, strange) = match offers.letter.clone() {
            Some(letter) if letter.stays_with(&wish.content.sender) => (Some(letter), false),
            letter => (None, letter.is_some()),
        };
        let signed = match copy {
            Some(copy) if offers.one_click.is_some() || strange => {
                self.signed_ways(wish, account, credentials, copy, own.is_none())
                    .await
            }
            // The mail is gone and its signature with it.
            _ => Ok(Ways::default()),
        };
        let signed = match signed {
            Ok(ways) => ways,
            Err(reason) => return self.put_off(wish, reason).await,
        };
        if let Some(url) = signed.request {
            return self.click(wish, url).await;
        }
        let letter = match own.or(signed.letter) {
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

    /// The addresses come from the very bytes that the signature covers, not
    /// from what was noted about the mail. The error says why nobody knows yet
    /// what is signed.
    async fn signed_ways(
        &self,
        wish: &Unsubscribe,
        account: &Account,
        credentials: &Arc<Credentials>,
        copy: MessageId,
        needs_letter: bool,
    ) -> Result<Ways, String> {
        let raw = match self.source(account, credentials, copy).await {
            Ok(raw) => raw,
            Err(
                error @ (MailError::NotOnServer
                | MailError::MessageNotFound(_)
                | MailError::FolderNotFound(_)
                | MailError::Refused(_)),
            ) => {
                tracing::debug!(%error, "a newsletter is left without its source");
                return Ok(Ways::default());
            }
            Err(error) => return Err(error.to_string()),
        };
        let vouchers = self.verifier.vouch(&raw).await;
        let mail = MimeParser.parse(&raw, None, ReadStage::Complete);
        let offers = mail.map(|mail| UnsubscribeOffers::of(&mail.content.bulk));
        let offers = offers.unwrap_or_default();
        let ways = Ways {
            request: offers
                .one_click
                .filter(|_| vouchers.request == Voucher::Signed),
            letter: offers.letter.filter(|_| vouchers.letter == Voucher::Signed),
        };
        let is_silent = vouchers.request == Voucher::NoAnswer
            || needs_letter && vouchers.letter == Voucher::NoAnswer;
        if ways.request.is_none() && is_silent && wish.attempts < DNS_ASKED {
            return Err("the DNS did not answer".into());
        }
        Ok(ways)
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
            body: UnsubscribeLetter::BODY.to_owned(),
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
