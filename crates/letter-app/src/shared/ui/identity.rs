use gpui::{
    App, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px, white,
};
use letter_accounts::Stamp as StampChoice;
use unicode_segmentation::UnicodeSegmentation;

use super::{
    icon::{IconName, icon},
    measure::dp,
};
use crate::shared::palette::Palette;

/// The first letters of up to two words.
fn initials(name: &str) -> SharedString {
    name.unicode_words()
        .take(2)
        .filter_map(|word| word.graphemes(true).next())
        .collect::<String>()
        .to_uppercase()
        .into()
}

/// A person, as a round monogram. It has no colour of its own, so that a list
/// of strangers does not look like a list of signals.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    size: f32,
}

impl Avatar {
    pub fn new(name: impl Into<SharedString>, size: f32) -> Self {
        Self {
            name: name.into(),
            size,
        }
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .size(dp(self.size))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(palette.raised)
            .border_1()
            .border_color(palette.border_strong)
            .text_color(palette.ink)
            .text_size(dp(if self.size < 30. { 12. } else { 14. }))
            .line_height(gpui::relative(1.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(initials(&self.name))
    }
}

fn first_letter(stamp: &StampChoice) -> String {
    let mut letters = stamp.short_name().graphemes(true);
    letters.next().unwrap_or("?").to_uppercase()
}

/// One of the user's accounts, as a postage stamp with the first letter of its
/// short name.
#[derive(IntoElement)]
pub struct Stamp {
    letter: SharedString,
    name: SharedString,
    color: u32,
    size: f32,
    is_struck: bool,
    is_large: bool,
}

impl Stamp {
    pub fn new(stamp: &StampChoice, size: f32) -> Self {
        Self {
            letter: first_letter(stamp).into(),
            name: stamp.short_name().to_owned().into(),
            color: stamp.color().rgb(),
            size,
            is_struck: false,
            is_large: false,
        }
    }

    /// Shows a second letter where others begin with the same one: the first
    /// in which their names differ.
    pub fn beside(mut self, others: &[&StampChoice]) -> Self {
        let first = |name: &str| name.to_lowercase().chars().next();
        let own = self.name.to_lowercase();
        let others: Vec<_> = others
            .iter()
            .map(|other| other.short_name().to_lowercase())
            .filter(|other| first(other) == first(&own))
            .collect();
        if others.is_empty() {
            return self;
        }
        let tells_apart = |(place, letter): &(usize, char)| {
            let mut others = others.iter();
            others.all(|other| other.chars().nth(*place) != Some(*letter))
        };
        let mut rest = own.chars().enumerate().skip(1);
        let second = rest.find(tells_apart).or(own.chars().enumerate().nth(1));
        if let Some((_, second)) = second {
            self.letter = format!("{}{second}", self.letter).into();
        }
        self
    }

    /// What stands on it.
    pub fn letters(&self) -> SharedString {
        self.letter.clone()
    }

    /// On white paper and higher than wide, where the mailboxes are the topic.
    pub fn large(mut self) -> Self {
        self.is_large = true;
        self
    }

    /// Grey with a line through it: this mailbox is not read.
    pub fn struck(mut self, is_struck: bool) -> Self {
        self.is_struck = is_struck;
        self
    }
}

impl RenderOnce for Stamp {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        /// The grey of a cancelled stamp. No account can choose it.
        const CANCELLED: u32 = 0x5c_65_77;
        let color = if self.is_struck {
            CANCELLED
        } else {
            self.color
        };
        let size = dp(self.size);
        let field = if self.is_large {
            IconName::StampLarge
        } else {
            IconName::Stamp
        };
        let share = if self.letter.chars().count() > 1 {
            0.46
        } else {
            0.55
        };
        div()
            .relative()
            .size(size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .when(self.is_large, |this| {
                this.child(
                    icon(IconName::StampLargeRim, size, white())
                        .absolute()
                        .inset_0(),
                )
            })
            .child(
                icon(field, size, gpui::rgb(color).into())
                    .absolute()
                    .inset_0(),
            )
            .child(
                div()
                    .relative()
                    .text_color(white())
                    .text_size(dp((self.size * share).clamp(10., 22.)))
                    .line_height(gpui::relative(1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.letter),
            )
            .when(self.is_struck, |this| {
                this.child(
                    icon(IconName::StampStruck, size, white())
                        .absolute()
                        .inset(px(0.)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use letter_accounts::StampColor;

    use super::*;

    #[test]
    fn stamps_with_one_letter_show_where_their_names_differ() {
        let stamp = |name| StampChoice::new(name, StampColor::default()).expect("a name");
        let (poshta, pochta, ops) = (stamp("poshta"), stamp("pochta"), stamp("ops"));
        let letters = |of: &StampChoice, others: &[&StampChoice]| {
            Stamp::new(of, 22.).beside(others).letter.to_string()
        };
        assert_eq!(letters(&poshta, &[&pochta, &ops]), "Ps");
        assert_eq!(letters(&pochta, &[&poshta, &ops]), "Pc");
        assert_eq!(letters(&ops, &[&poshta, &pochta]), "O");
    }
}
