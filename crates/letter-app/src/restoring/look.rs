//! Looks for lost letters away from the interface thread.

use std::{cell::RefCell, sync::Arc};

use gpui::{AppContext, Context};
use letter_attention::WordRules;
use letter_core::MessageContent;
use letter_language::{LostLetters, Vocabulary, lacks_letters};
use letter_mail::{MailStore, Message, MessageId};

use super::state::{Damage, Restorations, Seen, State};
use crate::{session::Session, translation::hear};

/// Mail that words are learned from: enough for the usual ones.
const LEARNED: usize = 1_500;
/// Texts that are read at a time, so that a search need not wait.
const AT_ONCE: usize = 100;

impl Session {
    /// Looks once at each open mail. The line above it comes first, the words
    /// follow when they are known.
    pub fn look_for_lost_letters(&mut self, cx: &mut Context<Self>) {
        let known = self.area::<Restorations>();
        // The rest of a text may come later.
        let is_new = |id: &MessageId, length: usize| {
            let seen = known.and_then(|known| known.seen.get(id));
            seen.is_none_or(|seen| seen.length != length)
        };
        let received = self.open_messages().iter();
        let new = received
            .filter(|it| !it.outgoing && it.has_text_here() && is_new(&it.id, it.body.len()));
        let new: Vec<_> = new
            .map(|it| (it.id, it.body.len(), it.subject.clone()))
            .collect();
        for (id, length, subject) in new {
            let state = State::Looking;
            let seen = &mut self.area_mut::<Restorations>().seen;
            seen.insert(id, Seen { length, state });
            self.look_at(id, subject, cx);
        }
    }

    fn look_at(&self, id: MessageId, subject: String, cx: &mut Context<Self>) {
        let store = self.services.store.clone();
        let looking = cx.background_spawn(async move { Damaged::find(&store, id, subject) });
        cx.spawn(async move |this, cx| {
            let found = looking.await;
            let known = this.update(cx, |session, cx| {
                let state = found.as_ref().map_or(State::Intact, |mail| {
                    let is_looking = mail.letters.is_some();
                    State::Damaged(Damage {
                        is_looking,
                        ..Damage::default()
                    })
                });
                session.judge(id, state, cx);
                let words = session.area::<Restorations>().map(|all| all.words.clone());
                (session.services.store.clone(), words.unwrap_or_default())
            });
            let (Some(mail), Ok((store, known))) = (found, known) else {
                return;
            };
            let Some((language, letters)) = mail.letters else {
                return;
            };
            let learning = cx.background_spawn(async move {
                let words = known.get(&language).cloned();
                let words = words.or_else(|| learn(&store, &language).map(Arc::new))?;
                Some((language, mend(&mail.texts, letters, words)))
            });
            let learned = learning.await;
            this.update(cx, |session, cx| {
                let (language, damage) = learned.unwrap_or_default();
                if let Some((_, words)) = &damage.known {
                    let known = &mut session.area_mut::<Restorations>().words;
                    known.entry(language).or_insert_with(|| words.clone());
                }
                session.judge(id, State::Damaged(damage), cx);
            })
            .ok();
        })
        .detach();
    }

    fn judge(&mut self, id: MessageId, state: State, cx: &mut Context<Self>) {
        let restorations = self.area_mut::<Restorations>();
        if let Some(seen) = restorations.seen.get_mut(&id) {
            seen.state = state;
            restorations.revision += 1;
            cx.notify();
        }
    }

    /// Between the text as it came and the one with its words.
    pub fn toggle_filled_in(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let restorations = self.area_mut::<Restorations>();
        if let Some(seen) = restorations.seen.get_mut(&id)
            && let State::Damaged(damage) = &mut seen.state
        {
            damage.is_as_sent = !damage.is_as_sent;
            restorations.revision += 1;
            cx.notify();
        }
    }
}

/// Whether a line above this mail has to say that letters are missing.
pub fn lacks_some(content: &MessageContent) -> bool {
    let versions = content.alternatives.iter().map(|it| &it.text);
    damaged_version(&content.subject, versions).is_some()
}

/// The same by what a bubble shows, while nobody has looked at the whole mail.
pub fn lacks_in_bubble(message: &Message, known: Option<&Restorations>) -> bool {
    let is_open = !message.outgoing && known.is_none_or(|known| known.is_unknown(message.id));
    is_open && damaged_version(&message.subject, [&message.body]).is_some()
}

/// The first version of the text that lacks letters, below the subject.
fn damaged_version<'a>(
    subject: &str,
    versions: impl IntoIterator<Item = &'a String>,
) -> Option<String> {
    let mut whole = versions
        .into_iter()
        .map(|text| [subject, "\n", text].concat());
    whole.find(|text| lacks_letters(text))
}

/// A mail that lacks letters.
struct Damaged {
    /// The subject, and after it every version of the text.
    texts: Vec<String>,
    /// What it lacks, and in which language, when that can be told.
    letters: Option<(String, LostLetters)>,
}

impl Damaged {
    /// Blocks on the store. `None` for a mail that has all its letters.
    fn find(store: &MailStore, id: MessageId, subject: String) -> Option<Self> {
        let content = store.content(id).inspect_err(|error| {
            tracing::warn!(%error, "a mail cannot be looked at for lost letters");
        });
        let versions = content.ok()?.alternatives.into_iter().map(|it| it.text);
        let texts: Vec<_> = std::iter::once(subject).chain(versions).collect();
        let whole = damaged_version(&texts[0], &texts[1..])?;
        let language = hear(store, &WordRules::new(), id);
        let letters = language.and_then(|language| {
            let letters = LostLetters::of(&whole, &language)?;
            Some((language, letters))
        });
        Some(Self { texts, letters })
    }
}

/// Blocks on the store. A part that cannot be read teaches nothing.
fn learn(store: &MailStore, language: &str) -> Option<Vocabulary> {
    let mut words = Vocabulary::of(language)?;
    let mut before = None;
    for _ in 0..LEARNED / AT_ONCE {
        let texts = store.written_texts(before, AT_ONCE).inspect_err(|error| {
            tracing::warn!(%error, "words cannot be learned from the mail");
        });
        let texts = texts.unwrap_or_default();
        let Some((last, _)) = texts.last() else {
            break;
        };
        before = Some(*last);
        texts.iter().for_each(|(_, text)| words.learn(text));
    }
    Some(words)
}

fn mend(texts: &[String], letters: LostLetters, words: Arc<Vocabulary>) -> Damage {
    let mut damage = Damage::default();
    if letters.is_sure() {
        let mended = texts
            .iter()
            .map(|text| Arc::new(letters.restore(text, &words)));
        let mended: Vec<_> = mended.collect();
        let counts: Vec<_> = mended.iter().map(|text| text.count()).collect();
        // One version of the text is on the screen, below the subject.
        let of_text = counts.iter().skip(1).max().copied();
        damage.count = counts.first().copied().unwrap_or_default() + of_text.unwrap_or_default();
        damage.mended = RefCell::new(texts.iter().cloned().zip(mended).collect());
    }
    damage.known = Some((letters, words));
    damage
}
