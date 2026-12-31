//! Joins the pile with the list: its numbers, its moves, and which row and
//! which yellow sheet are the same mail.

use gpui::{Context, Entity, prelude::*};
use letter_attention::{CaseId, ReturnItem};
use rust_i18n::t;

use super::{FirstLookPage, rest};
use crate::{
    session::{FirstLook, Session, attention::RowPointed},
    shared::{
        figures::{Pile, PileEvent, PileFacts, PileGroup},
        plural::plural,
    },
};

pub struct Figure {
    pub pile: Entity<Pile>,
    /// The case of each found sheet, in the order of the list.
    marks: Vec<CaseId>,
    /// The case whose sheet is under the pointer.
    pointed: Option<CaseId>,
    /// The row under the pointer.
    row: Option<CaseId>,
    /// What the pile was last told. Nothing before the first mail lay there.
    stage: Option<FirstLook>,
}

impl Figure {
    pub fn new(session: Entity<Session>, cx: &mut Context<FirstLookPage>) -> Self {
        let pile = cx.new(|cx| {
            let session = session.clone();
            Pile::new(PileFacts::default(), "", cx)
                .with_sunk_head(move |cx| rest::sunk_head(&session, cx))
        });
        cx.subscribe(&pile, FirstLookPage::follow_pile).detach();
        cx.subscribe(&session, |page, _, event: &RowPointed, cx| {
            page.figure.follow_row(event, cx);
        })
        .detach();
        Self {
            pile,
            marks: Vec::new(),
            pointed: None,
            row: None,
            stage: None,
        }
    }

    pub fn is_pointed(&self, case: CaseId) -> bool {
        self.pointed == Some(case)
    }

    /// The numbers of now. The pile stands up once, when mail is there to be
    /// seen, and sinks and returns with the decision.
    pub fn follow(&mut self, session: &Entity<Session>, cx: &mut Context<FirstLookPage>) {
        let session = session.read(cx);
        let Some(stage) = session.first_look() else {
            self.stage = None;
            return;
        };
        let (facts, marks) = facts(session);
        let total = facts.total();
        let is_all = marks.len() == session.attention.board.needs_me.len();
        let caption = caption(total, if is_all { marks.len() as u64 } else { 0 });
        let is_seen = session.shows_first_look() && !session.mail.is_reading && total > 0;
        let before = self.stage;
        if is_seen {
            self.stage = Some(stage);
        }
        self.marks = marks;
        let row = self.tab_of_row();
        self.pile.update(cx, |pile, cx| {
            // Other sheets lie down again, but the pointer is still on its row.
            if pile.show(facts, caption, cx) && row.is_some() {
                pile.raise(row, cx);
            }
            match (before, stage) {
                _ if !is_seen => {}
                (None, FirstLook::Undecided | FirstLook::Kept) => pile.rise(cx),
                // Decided on an earlier day: nothing happens now.
                (None, FirstLook::Started) => {
                    pile.sink(cx);
                    pile.finish(cx);
                }
                (Some(FirstLook::Undecided | FirstLook::Kept), FirstLook::Started) => pile.sink(cx),
                (Some(FirstLook::Started), FirstLook::Undecided | FirstLook::Kept) => {
                    pile.restore(cx)
                }
                _ => {}
            }
        });
    }

    fn follow_row(
        &mut self,
        RowPointed { item, is_over }: &RowPointed,
        cx: &mut Context<FirstLookPage>,
    ) {
        let ReturnItem::Case(case) = item else {
            return;
        };
        if *is_over {
            self.row = Some(*case);
        } else if self.row == Some(*case) {
            // The row that was entered next may have spoken first.
            self.row = None;
        } else {
            return;
        }
        let tab = self.tab_of_row();
        self.pile.update(cx, |pile, cx| pile.raise(tab, cx));
    }

    fn tab_of_row(&self) -> Option<usize> {
        let row = self.row?;
        self.marks.iter().position(|mark| *mark == row)
    }
}

impl FirstLookPage {
    fn follow_pile(&mut self, _: Entity<Pile>, event: &PileEvent, cx: &mut Context<Self>) {
        let case = |tab: usize| self.figure.marks.get(tab).copied();
        match event {
            PileEvent::Hovered(tab) => {
                self.figure.pointed = tab.and_then(case);
                cx.notify();
            }
            PileEvent::Opened(tab) => {
                if let Some(case) = case(*tab) {
                    self.session.update(cx, |session, cx| {
                        session.open_item(ReturnItem::Case(case), cx);
                    });
                }
            }
        }
    }
}

/// Every mailbox is a part of the pile. A find whose mailbox has no old mail
/// left lies in no part; it stands in the list only.
fn facts(session: &Session) -> (PileFacts, Vec<CaseId>) {
    let accounts = &session.accounts;
    let groups: Vec<_> = accounts
        .iter()
        .map(|account| PileGroup {
            name: account.address.clone().into(),
            count: session.old_mail(&account.id),
        })
        .collect();
    let (marks, found): (Vec<_>, Vec<_>) = session
        .found_cases()
        .into_iter()
        .filter_map(|case| {
            let group = accounts
                .iter()
                .position(|account| account.id == case.account)?;
            (groups[group].count > 0).then_some((case.id, group))
        })
        .unzip();
    let rest = t!("first_look.other_mailboxes");
    (PileFacts::new(groups, &found, rest), marks)
}

fn caption(total: u64, marks: u64) -> String {
    let words = plural("first_look.rest", total);
    if marks == 0 {
        return words;
    }
    format!("{words}, {}", plural("first_look.marked", marks))
}
