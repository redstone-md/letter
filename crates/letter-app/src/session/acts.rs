//! What the user does to mail. It is written down in order, shown, and carried
//! to the servers by the couriers.

use gpui::Context;
use letter_attention::{MessageKey, ReturnItem};
use letter_mail::{FolderRole, MailChange, MailError, MailStore, MessageId};
use rust_i18n::t;

use super::{Offer, Session, WayBack};
use crate::{
    app::dispatch::{ActLost, Dispatch, Written},
    bulk::BulkAct,
};

/// An act for messages that are all gone would do nothing and say it did.
fn keys_of(store: &MailStore, ids: &[MessageId]) -> anyhow::Result<Vec<MessageKey>> {
    let rows = store.rows_of(ids)?;
    match (rows.is_empty(), ids.first()) {
        (true, Some(id)) => Err(MailError::MessageNotFound(id.0).into()),
        _ => Ok(rows.into_iter().map(|row| row.key).collect()),
    }
}

impl Session {
    /// Writes something down after everything that was asked for before, and
    /// away from the interface. Errors are shown to the user.
    pub fn write_down<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Dispatch) -> anyhow::Result<T> + Send + 'static,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Option<T>, &mut Context<Self>) + 'static,
    ) {
        let dispatch = self.services.dispatch.clone();
        let answer = self.services.dispatch.line.add(move || work(&dispatch));
        self.run(
            async move { answer.await.map_err(|_| ActLost)? },
            cx,
            finish,
        );
    }

    /// Changes messages here and on their servers. When `finish` runs it is
    /// written down, unless the way back is void.
    pub fn change_mail(
        &mut self,
        change: MailChange,
        ids: Vec<MessageId>,
        reason: &'static str,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, &WayBack, &mut Context<Self>) + 'static,
    ) -> WayBack {
        let way_back = WayBack::of(ids.len());
        let trace = way_back.clone();
        let is_move = matches!(change, MailChange::Move(_) | MailChange::MoveTo(_));
        let services = self.services.clone();
        let work = move |dispatch: &Dispatch| {
            let moved = if is_move {
                keys_of(&services.store, &ids)
            } else {
                Ok(Vec::new())
            };
            let written = moved.and_then(|moved| {
                let written = dispatch.change(change, &ids, reason)?;
                services.desk.decisions.moved(moved.clone());
                Ok((written, moved))
            });
            trace.change(|trace| match &written {
                Ok((written, moved)) => {
                    trace.jobs.clone_from(&written.jobs);
                    trace.moved.clone_from(moved);
                }
                Err(_) => trace.is_void = true,
            });
            Ok(written?.0)
        };
        let done = way_back.clone();
        self.write_down(work, cx, move |session, written, cx| {
            finish(session, &done, cx);
            session.carry(written, cx);
        });
        way_back
    }

    /// Sends the couriers off and shows what is written down.
    pub fn carry(&mut self, written: Option<Written>, cx: &mut Context<Self>) {
        if let Some(written) = written {
            self.store_works_again(cx);
            self.send_off(&written);
            if written.brings_back {
                self.synchronize(cx);
            }
            self.look_at_running(cx);
        }
        self.reload(cx);
        // Mail in the trash stands in no place, and reading empties "From
        // people".
        self.reload_board(cx);
    }

    pub(super) fn send_off(&self, written: &Written) {
        for account in &written.accounts {
            self.call_for_jobs(account);
        }
    }

    pub fn toggle_flag(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let Some(flagged) = self.flip_star(id) else {
            return;
        };
        let change = MailChange::Flagged(flagged);
        let act = BulkAct::from(change.clone());
        let way_back = self.change_mail(change, vec![id], "", cx, |_, _, _| {});
        self.keep_change(way_back, act);
        cx.notify();
    }

    /// Changes the star on the screen and returns what it is now.
    fn flip_star(&mut self, id: MessageId) -> Option<bool> {
        let row = self.mail.rows.message(id);
        let open = self.mail.thread.iter().find(|message| message.id == id);
        let shown = row
            .map(|row| row.state.flagged)
            .or(open.map(|message| message.state.flagged));
        let flagged = match shown {
            Some(flagged) => !flagged,
            None => !self.services.store.message(id).ok()?.state.flagged,
        };
        if let Some(row) = self.mail.rows.message_mut(id) {
            row.state.flagged = flagged;
        }
        for message in self.mail.thread.iter_mut().filter(|it| it.id == id) {
            message.state.flagged = flagged;
        }
        Some(flagged)
    }

    /// The message leaves the list at once and returns if it cannot be written
    /// down.
    pub fn move_by_id(&mut self, id: MessageId, role: FolderRole, cx: &mut Context<Self>) {
        let Some(key) = self.key_of(id) else {
            return self.report(MailError::MessageNotFound(id.0));
        };
        let row = self.mail.rows.message(id).map(|it| it.folder);
        let open = self.mail.thread.iter().find(|it| it.id == id);
        let folder = row.or(open.map(|it| it.folder));
        let words = t!(format!("moved.{}", role.as_str())).into_owned();
        let mut folders = self.mail.folders.iter();
        if folders.any(|it| Some(it.id) == folder && it.role == role) {
            return self.inform(words, cx);
        }
        let (words, offer) = self.words_of_move(words, key, role);
        self.take_off_list(id, cx);
        let change = MailChange::Move(role);
        let act = BulkAct::from(change.clone());
        let way_back = self.change_mail(change, vec![id], "", cx, move |session, done, cx| {
            session.mail.moves.finish(id);
            if !done.is_void() {
                session.confirm(words, cx);
                session.offer(offer);
            }
        });
        self.keep_change(way_back, act);
    }

    /// A moved mail does not settle what it asks for.
    fn words_of_move(
        &self,
        words: String,
        key: MessageKey,
        role: FolderRole,
    ) -> (String, Option<Offer>) {
        if let Some(case) = self.attention.case_of(&key) {
            let words = format!("{words}. {}", t!("bar.case_stays"));
            return (words, Some(Offer::CloseCase(case.id)));
        }
        let item = ReturnItem::Mail(key);
        if role == FolderRole::Archive && self.attention.unclear_entry(&item).is_some() {
            return (format!("{words}. {}", t!("bar.unclear_stays")), None);
        }
        (words, None)
    }
}
