//! What the user has ticked in the preview, and what follows from it. No
//! drawing here.

use std::{collections::HashSet, sync::Arc};

use letter_attention::{ApprovedText, Hindrance, ProposedSentence};
use letter_mail::MessageId;

use crate::app::triage::{Consent, Rehearsal, RehearsedMail, Role, Why};

/// Why a mail is on the side that stays in sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kept {
    Why(Why),
    /// Nobody ticked its text.
    NotTicked,
}

/// Mails that stay in sight for the same reason, the newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptMails {
    pub kept: Kept,
    pub mails: Arc<Vec<RehearsedMail>>,
}

/// What the keys go through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Line {
    /// A text, or a newsletter.
    Text(usize),
    /// A sentence of a text, by its hash.
    Sentence(usize, u64),
    Kept(Kept),
}

pub struct Choice {
    pub rehearsal: Rehearsal,
    pub kept: Vec<KeptMails>,
    /// The mails of each text, shared with the list that shows them.
    mails: Vec<Arc<Vec<RehearsedMail>>>,
    ticked: HashSet<usize>,
    /// The text whose sentences are shown.
    open: Option<usize>,
}

impl Choice {
    /// `meant` is the mail the user pointed at.
    pub fn new(rehearsal: Rehearsal, meant: Option<MessageId>) -> Self {
        let texts = rehearsal.texts.iter().enumerate();
        let is_whole = matches!(rehearsal.consent, Consent::Newsletter(_));
        let ticked = texts.filter(|(_, text)| {
            let Some(proposed) = &text.proposed else {
                return is_whole;
            };
            // One that came once or twice is asked about when it is the one the
            // user pointed at.
            let is_the_one = proposed.hindrance == Some(Hindrance::SeenRarely)
                && text.mails.iter().any(|mail| Some(mail.id) == meant);
            text.is_meant && text.can_be_ticked() && (proposed.is_ticked || is_the_one)
        });
        let ticked = ticked.map(|(index, _)| index).collect();
        let mails = rehearsal.texts.iter();
        let mails = mails.map(|text| Arc::new(text.mails.clone())).collect();
        let mut choice = Self {
            kept: Vec::new(),
            mails,
            ticked,
            open: None,
            rehearsal,
        };
        choice.open = (0..choice.mails.len()).find(|index| choice.is_ticked(*index));
        choice.settle();
        choice
    }

    /// Newsletters are agreed to as a whole.
    pub fn has_ticks(&self) -> bool {
        matches!(self.rehearsal.consent, Consent::Texts(..))
    }

    pub fn is_ticked(&self, index: usize) -> bool {
        self.ticked.contains(&index)
    }

    /// Only the text the user pointed at, and it came too seldom to be sure.
    pub fn is_rare(&self) -> bool {
        let mut ticked = self.ticked.iter().peekable();
        ticked.peek().is_some()
            && ticked.all(|index| {
                self.rehearsal.texts[*index].hindrance() == Some(Hindrance::SeenRarely)
            })
    }

    pub fn is_empty(&self) -> bool {
        self.ticked.is_empty()
    }

    /// Whether anything here could be agreed to at all.
    pub fn is_possible(&self) -> bool {
        !self.has_ticks() || self.rehearsal.texts.iter().any(|it| it.can_be_ticked())
    }

    /// Mails that would have been quiet.
    pub fn quiet(&self) -> usize {
        let ticked = self
            .ticked
            .iter()
            .map(|index| &self.rehearsal.texts[*index]);
        ticked.map(|text| text.quiet()).sum()
    }

    /// Whether a line has to say "8 of 9".
    pub fn has_parts(&self) -> bool {
        let mut ticked = self.ticked.iter();
        ticked.any(|index| {
            let text = &self.rehearsal.texts[*index];
            text.quiet() < text.mails.len()
        })
    }

    /// Mails that stay in sight.
    pub fn visible(&self) -> usize {
        self.kept.iter().map(|kept| kept.mails.len()).sum()
    }

    /// Whether a trouble is among what becomes quiet.
    pub fn has_start(&self) -> bool {
        let mut ticked = self.ticked.iter();
        ticked.any(|index| self.rehearsal.texts[*index].role == Some(Role::Start))
    }

    /// Ticks a text, or takes the tick away. False when it cannot be ticked.
    pub fn toggle(&mut self, index: usize) -> bool {
        let text = self.rehearsal.texts.get(index);
        if !text.is_some_and(|text| text.can_be_ticked()) {
            return false;
        }
        if !self.ticked.remove(&index) {
            self.ticked.insert(index);
        }
        self.settle();
        true
    }

    /// The sentences of the text that is looked at, the required ones first.
    pub fn sentences(&self) -> Option<(usize, Vec<&ProposedSentence>)> {
        let index = self.open.filter(|index| self.is_ticked(*index))?;
        let proposed = self.rehearsal.texts[index].proposed.as_ref()?;
        let mut sentences: Vec<_> = proposed.sentences.iter().collect();
        sentences.sort_by_key(|sentence| sentence.missing_in > 0);
        (!sentences.is_empty()).then_some((index, sentences))
    }

    /// Changes whether a mail may lack a sentence. The mails of the text have
    /// to be tried again with what this returns.
    pub fn require(&mut self, index: usize, hash: u64) -> Option<ApprovedText> {
        let text = self.rehearsal.texts.get_mut(index)?;
        let proposed = text.proposed.as_mut()?;
        let mut same = proposed.sentences.iter_mut();
        let sentence = same.find(|sentence| sentence.hash == hash)?;
        sentence.is_required = !sentence.is_required;
        proposed.text.require(hash, sentence.is_required);
        Some(proposed.text.clone())
    }

    pub fn tried(&mut self, index: usize, mails: Vec<RehearsedMail>) {
        if let Some(text) = self.rehearsal.texts.get_mut(index) {
            self.mails[index] = Arc::new(mails.clone());
            text.mails = mails;
            self.settle();
        }
    }

    pub fn consent(&self) -> Consent {
        let Consent::Texts(party, _) = &self.rehearsal.consent else {
            return self.rehearsal.consent.clone();
        };
        let texts = self.rehearsal.texts.iter().enumerate();
        let texts = texts.filter(|(index, _)| self.is_ticked(*index));
        let texts = texts.filter_map(|(_, text)| Some(text.proposed.as_ref()?.text.clone()));
        Consent::Texts(party.clone(), texts.collect())
    }

    pub fn lines(&self) -> Vec<Line> {
        let texts = (0..self.mails.len()).map(Line::Text);
        let sentences = self
            .sentences()
            .map_or_else(Vec::new, |(index, sentences)| {
                let lines = sentences.iter();
                lines.map(|it| Line::Sentence(index, it.hash)).collect()
            });
        let kept = self.kept.iter().map(|kept| Line::Kept(kept.kept));
        texts.chain(sentences).chain(kept).collect()
    }

    /// Looks at a line: its text shows its sentences.
    pub fn look_at(&mut self, line: Line) {
        if let Line::Text(index) = line {
            self.open = Some(index);
        }
    }

    /// Exactly the mails that a line stands for.
    pub fn mails_of(&self, line: Line) -> Arc<Vec<RehearsedMail>> {
        let found = match line {
            Line::Text(index) | Line::Sentence(index, _) => self.mails.get(index),
            Line::Kept(kept) => {
                let same = self.kept.iter().find(|it| it.kept == kept);
                same.map(|it| &it.mails)
            }
        };
        found.cloned().unwrap_or_default()
    }

    fn settle(&mut self) {
        let mut kept: Vec<(Kept, Vec<RehearsedMail>)> = Vec::new();
        let mut keep = |reason: Kept, mail: &RehearsedMail| match kept
            .iter_mut()
            .find(|(known, _)| *known == reason)
        {
            Some((_, mails)) => mails.push(mail.clone()),
            None => kept.push((reason, vec![mail.clone()])),
        };
        for (index, text) in self.rehearsal.texts.iter().enumerate() {
            for mail in &text.mails {
                match mail.why {
                    Some(why) => keep(Kept::Why(why.plain()), mail),
                    None if !self.ticked.contains(&index) => keep(Kept::NotTicked, mail),
                    None => {}
                }
            }
        }
        for mail in &self.rehearsal.others {
            if let Some(why) = mail.why {
                keep(Kept::Why(why.plain()), mail);
            }
        }
        // What waits for the user first, what nobody ticked last.
        kept.sort_by_key(|(reason, _)| match reason {
            Kept::Why(Why::NeedsYou) => 0,
            Kept::Why(_) => 1,
            Kept::NotTicked => 2,
        });
        self.kept = kept
            .into_iter()
            .map(|(kept, mut mails)| {
                mails.sort_by_key(|mail| std::cmp::Reverse(mail.at));
                KeptMails {
                    kept,
                    mails: Arc::new(mails),
                }
            })
            .collect();
    }
}
