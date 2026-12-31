//! C: the code, the amount or the number that a mail is about.

use gpui::Context;
use letter_attention::{Standing, StoredAnalysis, What, first_amount, read_records};
use letter_mail::Message;
use rust_i18n::t;

use crate::{
    at_hand::{FreshCode, came_at},
    session::Session,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Fact {
    Text(String),
    Code(FreshCode),
    /// A code whose sender could be anybody. Whoever types it in somewhere may
    /// open an account to a stranger.
    UnprovenCode,
    Nothing,
}

fn fact_of(message: &Message, analysis: &StoredAnalysis) -> Fact {
    let text = format!("{}\n{}", message.subject, message.body);
    let facts = analysis.facts.as_ref();
    if let Some(code) = FreshCode::of(&message.subject, &message.body, came_at(message.id)) {
        let is_proven = facts.is_some_and(|it| it.sender.standing == Standing::Proven);
        return if is_proven {
            Fact::Code(code)
        } else {
            Fact::UnprovenCode
        };
    }
    if let Some(amount) = first_amount(&text) {
        return Fact::Text(amount.to_owned());
    }
    let findings = facts.into_iter().flat_map(|facts| &facts.text.findings);
    let mut numbers = findings.filter_map(|finding| match &finding.what {
        What::CaseNumber(number) => Some(number.clone()),
        _ => None,
    });
    numbers.next().map_or(Fact::Nothing, Fact::Text)
}

impl Session {
    pub(super) fn copy_fact(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.current_message() else {
            return;
        };
        let store = self.services.store.clone();
        let work = async move {
            let message = store.message(id)?;
            Ok(fact_of(&message, &read_records(&store.facts(id)?)))
        };
        self.run(work, cx, |session, fact, cx| match fact {
            // Whoever presses the key has read the mail, so a code whose time
            // seems over is copied, too.
            Some(Fact::Code(code)) => session.take_code(&code, cx),
            Some(Fact::Text(text)) => session.copy_text(text, cx),
            Some(Fact::UnprovenCode) => session.inform(t!("command.code_not_proven"), cx),
            Some(Fact::Nothing) => session.inform(t!("command.nothing_to_copy"), cx),
            None => {}
        });
    }
}
