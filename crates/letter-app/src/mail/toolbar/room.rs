//! Whether the tools of an open mail can say what they do.

use gpui::{App, Font, FontWeight, Hsla, SharedString, TextRun, Window, px};
use letter_mail::Message;
use rust_i18n::t;

use super::{super::Reader, LONGEST_ADDRESS, module_actions};
use crate::shared::ui::dp;

/// Size of the words on a tool.
const TEXT: f32 = 14.;
/// Size of the position and the address.
const NOTE: f32 = 12.;
/// What a tool needs beside its words: sign, key, and air.
const TOOL: f32 = 62.;
/// The usual width of an action of a module.
const MODULE: f32 = 150.;
/// Everything else in the line beside the position and the address: the way
/// back, spam, delete and star, the stamp and the two arrows.
const AROUND: f32 = 370.;

impl Reader {
    /// Whether the words of all actions fit into the measured pane, in the
    /// language that is spoken.
    pub(super) fn fits_words(&self, message: &Message, window: &Window, cx: &App) -> bool {
        let session = self.session.read(cx);
        let mut labels = vec![
            t!("letter.reply"),
            t!("letter.forward"),
            t!("action.archive"),
            t!("act.later"),
            t!("act.why"),
        ];
        labels.extend(session.can_finish().then(|| t!("act.done")));
        if session.attention.unclear_row(&message.key).is_some() {
            labels.extend([t!("act.needs_me"), t!("act.stay_visible")]);
        }
        let unit = dp(1.).to_pixels(window.rem_size());
        let measure = |text: String, size: f32| {
            let run = TextRun {
                len: text.len(),
                font: Font {
                    weight: FontWeight::MEDIUM,
                    ..window.text_style().font()
                },
                color: Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let text = SharedString::from(text);
            let system = window.text_system();
            system.shape_line(text, unit * size, &[run], None).width
        };
        let words = labels
            .into_iter()
            .map(|label| measure(label.into_owned(), TEXT) + unit * TOOL)
            .fold(px(0.), |sum, width| sum + width);
        let position = self.position_words(message, cx).unwrap_or_default();
        let address = session.account(&message.account);
        let address = address.map_or(px(0.), |it| measure(it.address.clone(), NOTE));
        let modules = module_actions(&self.session, cx).len() as f32;
        let around = measure(position, NOTE) + address.min(unit * LONGEST_ADDRESS);
        let needed = words + around + unit * (AROUND + modules * MODULE);
        self.width.is_some_and(|width| width >= needed)
    }
}
