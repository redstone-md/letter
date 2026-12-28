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
    pub is_struck: bool,
}

/// Text of this height, in pixels, or as a share of the text around it, is a
/// line of dots.
const DOTS: f32 = 2.0;
const SHARE_OF_DOTS: f32 = 0.1;
/// This far to the left or above, in pixels, nothing of an element is left.
const FAR_OUTSIDE: f32 = -500.0;
/// So much of a colour is no colour.
const TRACE: f32 = 0.05;

impl Look {
    pub fn read(style: &str) -> Self {
        let mut look = Self::default();
        let mut is_removed = false;
        let mut is_clear = false;
        let mut has_no_height = false;
        let mut cuts_overflow = false;
        let mut has_place = false;
        let mut is_far = false;
        for (name, value) in declarations(style) {
            let size = size_of(&value);
            let is_zero = || size.is_some_and(|(number, _)| number == 0.0);
            match name.as_str() {
                // The last of two counts.
                "display" => {
                    is_removed = value == "none";
                    look.is_shown = !is_removed;
                }
                "visibility" => look.is_unseen = Some(value == "hidden"),
                "opacity" => is_clear = size.is_some_and(|(number, _)| number <= TRACE),
                "position" => has_place = value != "static",
                "left" | "top" | "right" | "bottom" => is_far |= is_far_outside(size),
                "margin-left" | "margin-top" | "text-indent" if is_far_outside(size) => {
                    is_removed = true;
                }
                "transform" if value.contains("scale(0)") => is_removed = true,
                "text-decoration" | "text-decoration-line" => {
                    look.is_struck = value.contains("line-through");
                }
                "max-height" | "height" if is_zero() => has_no_height = true,
                "overflow" if value == "hidden" => cuts_overflow = true,
                "font-size" if is_tiny(size) => look.is_sizeless = Some(true),
                "font-size" if is_absolute(&value) => look.is_sizeless = Some(false),
                "white-space" => look.keeps_lines = value.starts_with("pre"),
                "border-left" => look.has_left_line = !value.starts_with(['0', 'n']),
                _ => {}
            }
        }
        look.is_gone =
            is_removed || is_clear || (has_no_height && cuts_overflow) || (has_place && is_far);
        look
    }
}

/// A number and its unit.
fn size_of(value: &str) -> Option<(f32, &str)> {
    let unit = value.trim_start_matches(|sign: char| sign.is_ascii_digit() || "+-.".contains(sign));
    let number = value[..value.len() - unit.len()].parse().ok()?;
    Some((number, unit))
}

fn is_tiny(size: Option<(f32, &str)>) -> bool {
    size.is_some_and(|(number, unit)| match unit {
        "em" | "rem" => number <= SHARE_OF_DOTS,
        "%" => number <= SHARE_OF_DOTS * 100.0,
        "px" | "pt" | "" => number <= DOTS,
        _ => number <= 0.0,
    })
}

fn is_far_outside(size: Option<(f32, &str)>) -> bool {
    size.is_some_and(|(number, unit)| match unit {
        "em" | "rem" => number * 16.0 <= FAR_OUTSIDE,
        "%" | "vw" | "vh" => number <= -100.0,
        _ => number <= FAR_OUTSIDE,
    })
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
    struck: HashSet<String>,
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
            if look.is_struck && depth == 0 {
                self.struck.extend(selectors(selector));
            }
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
        let mut is_hidden = false;
        for name in names_of(tag) {
            if self.shown.contains(&name) {
                return false;
            }
            is_hidden |= self.hidden.contains(&name);
        }
        is_hidden
    }

    pub fn strikes(&self, tag: &Tag<'_>) -> bool {
        !self.struck.is_empty() && names_of(tag).any(|name| self.struck.contains(&name))
    }
}

/// How a plain selector can call an element.
fn names_of(tag: &Tag<'_>) -> impl Iterator<Item = String> {
    let classes = tag.attribute("class").unwrap_or_default();
    let id = tag.attribute("id").unwrap_or_default();
    let mut names: Vec<_> = classes
        .split_whitespace()
        .map(|class| format!(".{class}"))
        .collect();
    if !id.is_empty() {
        names.push(format!("#{id}"));
    }
    names
        .into_iter()
        .flat_map(|name| [format!("{}{name}", tag.name), name])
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
