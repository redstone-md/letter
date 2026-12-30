//! How formatted text looks while it is written, and what formats it.

use gpui::{App, Context, Div, Hsla, KeyBinding, Window, actions, prelude::*};

use letter_settings::blanks_in;

use super::{
    TextField,
    actions::KEY_CONTEXT,
    lines::{Change, LineStyle},
    marks::{Mark, marks},
};
use crate::shared::keys::main_key;

actions!(
    text_field,
    [
        ToggleBullets,
        ToggleNumbers,
        ToggleQuote,
        ToggleBold,
        InsertLink,
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(main_key!("shift-o"), ToggleNumbers, context),
        KeyBinding::new(main_key!("shift-l"), ToggleBullets, context),
        KeyBinding::new(main_key!("shift-q"), ToggleQuote, context),
        KeyBinding::new(main_key!("b"), ToggleBold, context),
        KeyBinding::new(main_key!("shift-k"), InsertLink, context),
    ]);
}

/// What a stretch of text looks like beside the others.
#[derive(Clone, Copy)]
pub(super) enum Look {
    Bold,
    Link(Hsla),
    /// A place that is still to be filled in.
    Blank,
}

/// The text in stretches of one look, by their lengths. The signs look like
/// what they mark, so nothing moves under the cursor.
pub(super) fn looks(text: &str, link: Hsla) -> impl Iterator<Item = (usize, Option<Look>)> {
    let mut stretches = Vec::new();
    let mut done = 0;
    let marked = marks(text).map(|part| {
        let look = match part.mark {
            Mark::Bold => Look::Bold,
            Mark::Link(_) => Look::Link(link),
        };
        (part.range, look)
    });
    let blanks = blanks_in(text).into_iter();
    let mut parts: Vec<_> = blanks.map(|blank| (blank.range, Look::Blank)).collect();
    parts.extend(marked);
    parts.sort_by_key(|(range, _)| range.start);
    for (range, look) in parts {
        // One inside another looks like the outer one.
        if range.start >= done {
            stretches.push((range.start - done, None));
            stretches.push((range.len(), Some(look)));
            done = range.end;
        }
    }
    stretches.push((text.len() - done, None));
    stretches.into_iter().filter(|(len, _)| *len > 0)
}

const BOLD: &str = "**";
const ADDRESS: &str = "https://";

impl TextField {
    pub(super) fn register_formatting(element: Div, cx: &mut Context<Self>) -> Div {
        element
            .on_action(cx.listener(|this, _: &ToggleBullets, window, cx| {
                this.toggle_lines(LineStyle::Bullets, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleNumbers, window, cx| {
                this.toggle_lines(LineStyle::Numbers, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleQuote, window, cx| {
                this.toggle_lines(LineStyle::Quote, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleBold, window, cx| {
                this.toggle_bold(window, cx);
            }))
            .on_action(cx.listener(|this, _: &InsertLink, window, cx| {
                this.insert_link(window, cx);
            }))
    }

    /// Makes the selected words bold, or takes that back.
    pub fn toggle_bold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.formatted {
            return cx.propagate();
        }
        let range = self.buffer.selection();
        let words = self.buffer.selected_text();
        let core = words.trim();
        let plain = core.strip_prefix(BOLD).and_then(|it| it.strip_suffix(BOLD));
        let text = match plain {
            Some(plain) if !plain.is_empty() => words.replacen(core, plain, 1),
            _ if core.is_empty() => format!("{words}{BOLD}{BOLD}"),
            // Bold ends with its line, and so do the signs.
            _ => words
                .split('\n')
                .map(|line| match line.trim() {
                    "" => line.to_owned(),
                    core => line.replacen(core, &format!("{BOLD}{core}{BOLD}"), 1),
                })
                .collect::<Vec<_>>()
                .join("\n"),
        };
        let is_empty = core.is_empty();
        let start = range.start;
        let end = start + text.len() - if is_empty { BOLD.len() } else { 0 };
        let change = Change {
            range,
            text,
            cursor: end,
        };
        self.apply(&change, window, cx);
        if !is_empty {
            self.move_cursor(start, false, window, cx);
            self.move_cursor(end, true, window, cx);
        }
    }

    /// Makes a link of the selected words. An address in the clipboard is taken
    /// as its target.
    pub fn insert_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.formatted {
            return cx.propagate();
        }
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        let copied = copied.map(|text| text.trim().to_owned());
        let is_address = |text: &String| {
            let has_scheme = text.starts_with(ADDRESS) || text.starts_with("http://");
            has_scheme
                && !text.contains(|sign: char| sign.is_whitespace() || "()<>\"".contains(sign))
        };
        let copied = copied.filter(is_address);
        let words = self.buffer.selected_text().replace(['[', ']', '\n'], " ");
        let words = words.trim();
        let address = copied.as_deref().unwrap_or(ADDRESS);
        let text = format!("[{words}]({address})");
        let range = self.buffer.selection();
        // On what is missing: the words, else the address.
        let cursor = if words.is_empty() {
            range.start + 1
        } else if copied.is_none() {
            range.start + text.len() - 1
        } else {
            range.start + text.len()
        };
        self.apply(
            &Change {
                range,
                text,
                cursor,
            },
            window,
            cx,
        );
    }
}
