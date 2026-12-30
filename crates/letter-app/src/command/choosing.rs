//! What Enter, a click and Ctrl+S do with a line of the command field.

use gpui::Context;

use super::{
    field::{CommandField, Finished},
    item::Target,
};

impl CommandField {
    /// Enter, or Ctrl+S with `saves`.
    pub(super) fn choose(&mut self, saves: bool, cx: &mut Context<Self>) {
        if self.is_searching && self.selected.is_none() {
            // The first line may be another one in a moment.
            self.is_awaited = !saves;
            return;
        }
        if let Some((_, item)) = self.current().filter(|(_, it)| it.hindrance.is_none()) {
            let target = item.target.clone();
            self.follow(target, saves, cx);
        }
    }

    pub(super) fn follow(&mut self, target: Target, saves: bool, cx: &mut Context<Self>) {
        if saves && !matches!(target, Target::File { .. }) {
            return;
        }
        if let Target::Run(command) = target {
            return cx.emit(Finished::Run(command));
        }
        let text = self.text(cx);
        if matches!(target, Target::AskServers) {
            // The answers come into this field.
            return self
                .session
                .update(cx, |session, cx| session.ask_servers(&text, cx));
        }
        self.session.update(cx, |session, cx| match target {
            Target::File {
                message,
                index,
                is_proven,
            } => match (saves, is_proven) {
                (true, _) => session.save_file_of(message, index, cx),
                (_, true) => session.with_message(message, cx, move |session, mail, cx| {
                    session.open_attachment(mail, index, cx);
                }),
                _ => session.open_message(message, cx),
            },
            Target::Mail(id) => session.open_result(id, &text, cx),
            Target::AllMail => session.show_results(&text, cx),
            Target::Person(email) => session.show_person(&email, cx),
            Target::Scope(scope) => session.open_found_scope(scope, cx),
            Target::WriteTo(to) => session.write_to(to, cx),
            Target::Run(_) | Target::AskServers => {}
        });
        cx.emit(Finished::Went);
    }
}
