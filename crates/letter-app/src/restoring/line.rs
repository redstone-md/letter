//! The one line above a mail that lacks letters.

use gpui::{App, Div, Entity, SharedString};
use letter_mail::Message;
use rust_i18n::t;

use super::Restorations;
use crate::{
    attention::TextLink,
    session::Session,
    shared::{
        plural::plural,
        ui::{IconName, quiet_line},
    },
    translation::Translations,
};

/// Nothing for a mail that has all its letters.
pub fn lost_letters_line(message: &Message, session: &Entity<Session>, cx: &App) -> Option<Div> {
    let state = session.read(cx);
    let damage = state.area::<Restorations>()?.damage(message.id)?;
    let translations = state.area::<Translations>();
    let is_translated = translations.is_some_and(|all| all.shown(message.id).is_some());
    let has_words = damage.count > 0 && !is_translated;
    let more = if is_translated {
        Some(t!("letter.translation_unsure").into_owned())
    } else if has_words && !damage.is_as_sent {
        Some(plural("letter.filled_in", damage.count as u64))
    } else if damage.is_looking {
        // Nobody has to read a line twice.
        None
    } else {
        Some(t!("letter.arrived_so").into_owned())
    };
    let link = has_words.then(|| {
        let label = if damage.is_as_sent {
            t!("letter.fill_in")
        } else {
            t!("translation.show_original")
        };
        let (session, id) = (session.clone(), message.id);
        let name = SharedString::from(format!("lost-letters-{}", id.0));
        TextLink::new(name, label.into_owned(), move |_, _, cx| {
            session.update(cx, |session, cx| session.toggle_filled_in(id, cx));
        })
    });
    let words = std::iter::once(t!("letter.lost_letters").into_owned()).chain(more);
    let words = words.collect::<Vec<_>>().join(" ");
    Some(quiet_line(IconName::Info, words, link, cx))
}
