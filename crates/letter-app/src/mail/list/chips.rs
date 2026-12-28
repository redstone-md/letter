//! What narrows the list where it stands.

use gpui::{Context, Div, div, prelude::*};
use letter_mail::FolderRole;
use rust_i18n::t;

use super::ListPane;
use crate::{
    attention::TextLink,
    mail::groups::Tab,
    session::{ListChip, Session},
    shared::ui::{Chip, IconName, dp},
};

fn look_of(chip: ListChip) -> (&'static str, IconName) {
    match chip {
        ListChip::Unread => ("list.chips.unread", IconName::Mail),
        ListChip::Files => ("list.chips.files", IconName::Paperclip),
        ListChip::People => ("list.chips.people", IconName::Users),
        ListChip::Notices => ("list.chips.notices", IconName::Infrastructure),
        ListChip::Newsletters => ("list.chips.newsletters", IconName::Newspaper),
        ListChip::Money => ("list.chips.money", IconName::Money),
    }
}

impl Session {
    /// The list goes back to its top with every change.
    fn toggle_chip(&mut self, chip: ListChip, cx: &mut Context<Self>) {
        self.mail.chips.toggle(chip);
        self.mail.cursor = None;
        self.reload(cx);
    }

    /// Every list of messages but the results of a search, which have chips of
    /// their own.
    pub(super) fn has_chips(&self) -> bool {
        !self.is_messenger() && self.mail.query.is_empty() && !self.is_at_place()
    }
}

impl ListPane {
    pub(super) fn chips(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        // Beside an open mail there is no room for words.
        let has_icons = session.is_wide();
        // Of the user's own mail all is read and nothing is a newsletter.
        let is_own = matches!(
            session.scope_role(),
            Some(FolderRole::Sent | FolderRole::Drafts)
        );
        let chips = ListChip::ALL.into_iter();
        let chips = chips.filter(|chip| !is_own || *chip == ListChip::Files);
        let chips = chips.map(|chip| {
            let (name, symbol) = look_of(chip);
            Chip::new(
                ("chip", chip as usize),
                t!(name).into_owned(),
                session.mail.chips.has(chip),
                cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.toggle_chip(chip, cx));
                }),
            )
            .when(has_icons, |this| this.icon(symbol))
        });
        let as_groups = [
            (ListChip::Notices, Tab::Notices),
            (ListChip::Newsletters, Tab::Newsletters),
        ];
        let as_groups = as_groups
            .into_iter()
            .find(|(chip, _)| session.mail.chips.has(*chip))
            .map(|(_, tab)| {
                let open = cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.show_groups(Some(tab), cx));
                });
                TextLink::new("as-groups", t!("groups.link"), open)
            });
        div()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(4.))
            .children(chips)
            .children(as_groups.map(|link| div().ml(dp(12.)).child(link)))
    }
}
