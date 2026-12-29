//! Asks the store away from the interface, and takes its answer.

use std::{sync::atomic::Ordering, time::Duration};

use gpui::{AppContext, Context};

use super::{
    super::{
        finder::{Found, Search},
        item::{Item, Target},
        reach::lacks_mail,
    },
    CommandField,
};
use crate::shared::errors::describe;

/// Mail that arrives while nothing was found is looked through so often.
const AGAIN: Duration = Duration::from_secs(3);

impl CommandField {
    /// Nothing was found, and mail is still on its way: what arrives is looked
    /// through without another key.
    pub(super) fn look_again(&mut self, cx: &mut Context<Self>) {
        let found = self.found.as_ref().filter(|_| !self.is_searching);
        if self.looking_again.is_some() || !found.is_some_and(|it| lacks_mail(&it.results)) {
            return;
        }
        self.looking_again = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AGAIN).await;
            this.update(cx, |this, cx| {
                this.looking_again = None;
                let number = this.newest.fetch_add(1, Ordering::Relaxed) + 1;
                this.search(number, Duration::ZERO, cx);
            })
            .ok();
        }));
    }

    pub(super) fn search(&mut self, number: usize, pause: Duration, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let services = session.services.clone();
        let search = Search {
            query: self.query.clone(),
            account: session.account_with(&session.sender_for(None)),
            number,
            newest: self.newest.clone(),
        };
        // A newer text drops this task and with it the older answer.
        self.searching = Some(cx.spawn(async move |this, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let work = cx.background_spawn(async move { search.run(&services) });
            let answer = work.await;
            this.update(cx, |this, cx| this.take_answer(answer, cx))
                .ok();
        }));
    }

    fn take_answer(&mut self, answer: anyhow::Result<Option<Found>>, cx: &mut Context<Self>) {
        self.is_searching = false;
        match answer {
            Ok(Some(found)) => self.found = Some(found),
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "a search failed");
                self.found = None;
                self.fault = Some(describe(&error));
            }
        }
        self.build_rows(cx);
        // Nobody has seen yet that Enter would carry out a command: whoever
        // looks for "archive" and finds nothing archives nothing.
        let is_command = |item: &Item| matches!(item.target, Target::Run(_));
        let is_unseen = self.current().is_some_and(|(_, item)| is_command(item));
        if std::mem::take(&mut self.is_awaited) && !is_unseen {
            self.choose(false, cx);
        }
    }
}
