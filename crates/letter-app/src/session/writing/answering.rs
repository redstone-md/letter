//! An answer before anybody wrote a word of it: to whom, from which address,
//! above which quotation.

use std::sync::Arc;

use gpui::{App, Context};
use letter_accounts::{Account, AccountId};
use letter_attention::{CaseId, CaseState, Ledger, MessageKey};
use letter_html::PictureLoader;
use letter_mail::{
    AnswerTo, Draft, DraftFile, DraftFileRole, HtmlBody, MailError, Message, Original, OriginalText,
};
use rust_i18n::t;
use tokio::task::spawn_blocking;
use url::Url;

use super::{
    AfterSending, LetterFile,
    checks::{Surroundings, accounts_in, domains_in},
};
use crate::{app::services::Services, session::Session, shared::dates::DateLabel};

/// A bigger design is quoted as text: it is stored with every change of the
/// draft, and nobody reads it again.
const LARGEST_DESIGN: usize = 256 * 1024;
/// Of a long conversation its end says who belongs to it.
const LOOKED_AT: usize = 30;

/// What is known of the mail that is answered.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub account: AccountId,
    pub answers: MessageKey,
    pub one: Draft,
    pub all: Draft,
    pub quote: Option<Quote>,
    pub around: Surroundings,
    /// The open case it belongs to, and how such a case usually ends.
    pub case: Option<(CaseId, AfterSending)>,
}

/// An earlier mail inside a letter, with its pictures apart.
#[derive(Debug, Clone)]
pub struct Quote {
    pub original: Original,
    pub pictures: Vec<LetterFile>,
}

impl Quote {
    pub(super) fn new(original: Original) -> Self {
        let mut draft = Draft {
            original: Some(original),
            ..Draft::default()
        };
        let files = draft.take_files().into_iter();
        Self {
            pictures: files.map(|file| LetterFile::Kept(Arc::new(file))).collect(),
            original: draft
                .original
                .unwrap_or(Original::Quoted(OriginalText::default())),
        }
    }
}

impl Prepared {
    pub fn draft(&self, to: AnswerTo) -> &Draft {
        match to {
            AnswerTo::One => &self.one,
            AnswerTo::All => &self.all,
        }
    }

    fn read(services: &Services, account: &Account, key: &MessageKey) -> anyhow::Result<Self> {
        let store = &services.store;
        let id = store.ids_of(key)?.first().copied();
        let id = id.ok_or(MailError::MessageNotFound(0))?;
        let (message, content) = (store.message(id)?, store.content(id)?);
        let one = Draft::answer(&message, &content, account, AnswerTo::One);
        let mut around = Surroundings {
            written_to: one.from.as_ref().map(|from| from.email.clone()),
            ..Surroundings::default()
        };
        let thread = store.thread(&message.account, &message.thread_key)?;
        for earlier in thread.iter().rev().take(LOOKED_AT) {
            let content = store.content(earlier.id)?;
            let people = content.from.iter().chain(&content.reply_to);
            let people = people.chain(content.recipients());
            around
                .thread
                .extend(people.map(|it| it.email.to_lowercase()));
            if !earlier.outgoing {
                around.accounts.extend(accounts_in(&earlier.body));
                around.domains.extend(domains_in(&earlier.body));
            }
        }
        let case = services.work.case_of(key)?;
        let case = case.filter(|case| case.state == CaseState::NeedsMe);
        let html = store
            .html(id)?
            .filter(|html| html.markup.len() <= LARGEST_DESIGN);
        Ok(Self {
            account: message.account.clone(),
            answers: key.clone(),
            all: Draft::answer(&message, &content, account, AnswerTo::All),
            one,
            quote: quote(&message, html),
            around,
            case: case.map(|case| (case.id, AfterSending::usual(&case.content))),
        })
    }
}

fn quote(message: &Message, html: Option<HtmlBody>) -> Option<Quote> {
    if message.body.trim().is_empty() && html.is_none() {
        return None;
    }
    let when = DateLabel::new(message.sent_at).in_full();
    let who = message.from.typed();
    Some(Quote::new(Original::Quoted(OriginalText {
        intro: t!("compose.they_wrote", when = when, who = who).into_owned(),
        text: message.body.clone(),
        html,
    })))
}

impl Session {
    /// Reads what an answer to a message begins with. With `with_pictures` the
    /// quotation takes along the pictures that the user has loaded.
    pub fn begin_answer(
        &self,
        key: MessageKey,
        with_pictures: bool,
        cx: &mut Context<Self>,
        prepared: impl FnOnce(Prepared, &mut App) + 'static,
    ) {
        let Some(account) = self.account(key.account()).cloned() else {
            return;
        };
        let services = self.services.clone();
        let work = async move {
            let (reading, pictures) = (services.clone(), services.pictures.clone());
            let read = move || Prepared::read(&reading, &account, &key);
            let mut prepared = spawn_blocking(read).await??;
            if with_pictures && let Some(quote) = prepared.quote.take() {
                prepared.quote = Some(with_loaded_pictures(quote, &pictures).await);
            }
            Ok(prepared)
        };
        self.run(work, cx, |_, found, cx| {
            if let Some(found) = found {
                // Whoever asked reads the session, which is taken here.
                cx.defer(move |cx| prepared(found, cx));
            }
        });
    }
}

/// Pictures that the loader does not give stay behind; their description takes
/// their place.
pub(super) async fn with_loaded_pictures(
    mut quote: Quote,
    loader: &Arc<dyn PictureLoader>,
) -> Quote {
    let (Original::Quoted(text) | Original::Forwarded(text)) = &mut quote.original else {
        return quote;
    };
    let Some(html) = &mut text.html else {
        return quote;
    };
    let mut loaded = Vec::new();
    for address in html.remote_pictures() {
        let Ok(url) = Url::parse(&address) else {
            continue;
        };
        let (given, picture) = tokio::sync::oneshot::channel();
        loader.load(
            url,
            Box::new(move |picture| {
                let _nobody_waits = given.send(picture);
            }),
        );
        if let Ok(Some(picture)) = picture.await {
            loaded.push((address, picture.to_vec()));
        }
    }
    html.embed(loaded);
    let taken = std::mem::take(&mut html.images).into_iter();
    quote.pictures.extend(taken.map(|picture| {
        LetterFile::Kept(Arc::new(DraftFile {
            role: DraftFileRole::OriginalPicture,
            name: picture.content_id,
            data: picture.data,
        }))
    }));
    quote
}
