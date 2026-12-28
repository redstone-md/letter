use std::collections::HashSet;

use super::lexer::Tag;

/// What a style says about the visibility of an element.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Look {
    /// Nothing inside can be seen, whatever it says itself.
    pub is_gone: bool,
    pub is_shown: bool,
    /// Text without height, until an element inside sets its own size.
    pub is_sizeless: Option<bool>,
    /// `visibility`, which an element inside may set back.
    pub is_unseen: Option<bool>,
    pub keeps_lines: bool,
    pub has_left_line: bool,
}

impl Look {
    pub fn read(style: &str) -> Self {
        let mut look = Self::default();
        let mut is_removed = false;
        let mut is_clear = false;
        let mut has_no_height = false;
        let mut cuts_overflow = false;
        for (name, value) in declarations(style) {
            let is_zero = || {
                let number =
                    value.trim_end_matches(|sign: char| sign.is_alphabetic() || sign == '%');
                number.parse::<f32>().is_ok_and(|number| number == 0.0)
            };
            match name.as_str() {
                // The last of two counts.
                "display" => {
                    is_removed = value == "none";
                    look.is_shown = !is_removed;
                }
                "visibility" => look.is_unseen = Some(value == "hidden"),
                "opacity" => is_clear = is_zero(),
                "max-height" | "height" if is_zero() => has_no_height = true,
                "overflow" if value == "hidden" => cuts_overflow = true,
                "font-size" if is_zero() => look.is_sizeless = Some(true),
                "font-size" if is_absolute(&value) => look.is_sizeless = Some(false),
                "white-space" => look.keeps_lines = value.starts_with("pre"),
                "border-left" => look.has_left_line = !value.starts_with(['0', 'n']),
                _ => {}
            }
        }
        look.is_gone = is_removed || is_clear || (has_no_height && cuts_overflow);
        look
    }
}

/// Any other size is a share of the size around it.
fn is_absolute(size: &str) -> bool {
    let units = ["px", "pt", "rem", "small", "medium", "large", "cm", "mm"];
    units.iter().any(|unit| size.ends_with(unit))
}

fn declarations(style: &str) -> impl Iterator<Item = (String, String)> {
    style.split(';').filter_map(|declaration| {
        let (name, value) = declaration.split_once(':')?;
        let value = value.trim().to_ascii_lowercase();
        let value = value.trim_end_matches("!important").trim_end();
        Some((name.trim().to_ascii_lowercase(), value.to_owned()))
    })
}

/// The rules of a page that hide elements. Only a plain class, id or tag with
/// one is understood; what another rule shows again counts as visible.
#[derive(Debug, Default)]
pub(super) struct Sheet {
    hidden: HashSet<String>,
    shown: HashSet<String>,
}

impl Sheet {
    /// A style only for paper or for small screens (`media`) hides nothing, like
    /// the same rule inside `@media`.
    pub fn add(&mut self, media: Option<&str>, css: &str) {
        let media = media.unwrap_or_default().trim();
        let is_general = ["", "all", "screen"]
            .iter()
            .any(|known| media.eq_ignore_ascii_case(known));
        let around = usize::from(!is_general);
        let mut rest = css;
        let mut depth = around;
        while let Some(at) = rest.find(['{', '}']) {
            let (selector, after) = rest.split_at(at);
            rest = &after[1..];
            if after.starts_with('}') {
                depth = depth.saturating_sub(1).max(around);
                continue;
            }
            let selector = selector.rsplit(';').next().unwrap_or_default();
            if selector.contains('@') {
                depth += 1;
                continue;
            }
            let (block, after) = rest.split_once('}').unwrap_or((rest, ""));
            rest = after;
            let look = Look::read(block);
            if (look.is_gone || look.is_unseen == Some(true)) && depth == 0 {
                self.hidden.extend(selectors(selector));
            } else if look.is_shown {
                self.shown.extend(selectors(selector));
            }
        }
    }

    pub fn hides(&self, tag: &Tag<'_>) -> bool {
        if self.hidden.is_empty() {
            return false;
        }
        let classes = tag.attribute("class").unwrap_or_default();
        let id = tag.attribute("id").unwrap_or_default();
        let names = classes
            .split_whitespace()
            .map(|class| format!(".{class}"))
            .chain((!id.is_empty()).then(|| format!("#{id}")))
            .flat_map(|name| [format!("{}{name}", tag.name), name]);
        let mut is_hidden = false;
        for name in names {
            if self.shown.contains(&name) {
                return false;
            }
            is_hidden |= self.hidden.contains(&name);
        }
        is_hidden
    }
}

/// The words that a sheet puts before or after an element. Most are only
/// `content: ""`.
pub(super) fn added_words(css: &str) -> impl Iterator<Item = &str> {
    css.split("content:").skip(1).filter_map(|rest| {
        let value = rest.trim_start();
        let quote = value.chars().next().filter(|sign| "\"'".contains(*sign))?;
        let (words, _) = value[1..].split_once(quote)?;
        words.contains(char::is_alphanumeric).then_some(words)
    })
}

/// `.preheader, td.hide` as single selectors; comments are cut out first.
fn selectors(list: &str) -> impl Iterator<Item = String> {
    let list = list.rsplit_once("*/").map_or(list, |(_, list)| list);
    list.split(',')
        .map(str::trim)
        .filter(|one| {
            one.contains(['.', '#']) && !one.contains(|sign: char| " >:[+~".contains(sign))
        })
        .map(str::to_owned)
}
