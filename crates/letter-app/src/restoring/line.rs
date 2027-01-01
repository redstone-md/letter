//! The one line above a mail that lacks letters.

use gpui::{App, Div, Entity, FontWeight, SharedString, div, prelude::*};
use letter_mail::Message;
use rust_i18n::t;

use super::Restorations;
use crate::{
    attention::TextLink,
    session::Session,
    shared::{
        plural::plural,
        ui::{IconName, dp, quiet_line},
    },
    translation::Translations,
};

/// As many words as a usual mail gets back.
const USUAL: u64 = 20;

/// Nothing for a mail that has all its letters. `lacks_letters` is what was
/// known together with the text, before anybody looked for the words.
pub fn lost_letters_line(
    message: &Message,
    lacks_letters: bool,
    session: &Entity<Session>,
    cx: &App,
) -> Option<Div> {
    let state = session.read(cx);
    let known = state.area::<Restorations>();
    let damage = known.and_then(|known| known.damage(message.id));
    let is_expected = lacks_letters && !known.is_some_and(|known| known.is_intact(message.id));
    if damage.is_none() && !is_expected {
        return None;
    }
    let is_looking = damage.is_none_or(|damage| damage.is_looking);
    let is_as_sent = damage.is_some_and(|damage| damage.is_as_sent);
    let count = damage.map_or(0, |damage| damage.count as u64);
    let translations = state.area::<Translations>();
    let is_translated = translations.is_some_and(|all| all.shown(message.id).is_some());
    let has_words = count > 0 && !is_translated;
    let more = if is_translated {
        Some(t!("letter.translation_unsure").into_owned())
    } else if has_words && !is_as_sent {
        Some(plural("letter.filled_in", count))
    } else if is_looking {
        // Nobody has to read a line twice.
        None
    } else {
        Some(t!("letter.arrived_so").into_owned())
    };
    let link = has_words.then(|| {
        let (session, id) = (session.clone(), message.id);
        let name = SharedString::from(format!("lost-letters-{}", id.0));
        TextLink::new(name, link_words(is_as_sent), move |_, _, cx| {
            session.update(cx, |session, cx| session.toggle_filled_in(id, cx));
        })
    });
    let line = quiet_line(IconName::Info, words(more), link, cx);
    // The words are found a moment after the text is there, which must not go
    // down for them: the line has the height of all that it may say.
    let room = [
        (plural("letter.filled_in", USUAL), link_words(false)),
        (t!("letter.arrived_so").into_owned(), link_words(true)),
    ];
    let room = room.map(|(more, label)| {
        let link = div().h(dp(28.)).flex_none().whitespace_nowrap();
        let link = link.font_weight(FontWeight::MEDIUM).child(label);
        quiet_line(IconName::Info, words(Some(more)), [link], cx).invisible()
    });
    let layers = room.into_iter().chain([line]);
    let layers = layers.map(|layer| layer.col_start(1).row_start(1));
    Some(div().grid().grid_cols(1).children(layers))
}

fn words(more: Option<String>) -> String {
    let words = std::iter::once(t!("letter.lost_letters").into_owned()).chain(more);
    words.collect::<Vec<_>>().join(" ")
}

fn link_words(is_as_sent: bool) -> String {
    let words = if is_as_sent {
        t!("letter.fill_in")
    } else {
        t!("translation.show_original")
    };
    words.into_owned()
}
