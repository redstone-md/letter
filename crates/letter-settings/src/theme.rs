use std::{fs, path::Path, str::FromStr};

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ThemeError {
    #[error("\"{0}\" is not a colour like #1f4fd1")]
    InvalidColor(String),
}

/// An opaque colour written as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct HexColor(pub u32);

impl FromStr for HexColor {
    type Err = ThemeError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6)
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(Self)
            .ok_or_else(|| ThemeError::InvalidColor(text.to_owned()))
    }
}

impl TryFrom<String> for HexColor {
    type Error = ThemeError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeKind {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Theme {
    /// The file name without its extension.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    pub canvas: HexColor,
    pub surface: HexColor,
    pub raised: HexColor,
    pub hover: HexColor,
    pub selected: HexColor,
    pub border: HexColor,
    pub text: HexColor,
    pub muted: HexColor,
    pub accent: HexColor,
    pub on_accent: HexColor,
    pub signal: HexColor,
    pub bubble: HexColor,
    pub own_bubble: HexColor,
    // Themes written before these existed get them derived from the others.
    /// Outlines of buttons and cards.
    pub border_strong: Option<HexColor>,
    /// Outlines of checkboxes, switches and fields.
    pub bar: Option<HexColor>,
    /// Icons of senders and the edge of undecided mail.
    pub ink: Option<HexColor>,
    /// Marks of what needs no attention.
    pub quiet: Option<HexColor>,
    pub accent_hover: Option<HexColor>,
    /// Behind a line that says what is lost.
    pub signal_background: Option<HexColor>,
    /// The desk around the page can have colours of its own. Without them it
    /// uses `canvas`, `text`, `muted` and `selected`.
    pub sidebar: Option<HexColor>,
    /// The colour at the bottom of the desk, which starts with `sidebar`.
    pub sidebar_end: Option<HexColor>,
    pub sidebar_text: Option<HexColor>,
    pub sidebar_muted: Option<HexColor>,
    pub sidebar_selected: Option<HexColor>,
    /// The button that begins a letter. White stands on it.
    pub compose: Option<HexColor>,
    /// Short notes, like the one that offers to undo. White stands on it.
    pub note: Option<HexColor>,
    /// The bar about the ticked rows of a list.
    pub selection_bar: Option<HexColor>,
}

impl Theme {
    /// Reads the text of a theme file.
    pub fn parse(id: &str, text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str::<Self>(text).map(|theme| Self {
            id: id.to_owned(),
            ..theme
        })
    }
}

const BUILT_IN: &[(&str, &str)] = &[
    ("airmail", include_str!("../themes/airmail.toml")),
    ("night-post", include_str!("../themes/night-post.toml")),
    ("kraft", include_str!("../themes/kraft.toml")),
];

/// Built-in themes followed by the user's own.
#[derive(Debug, Clone)]
pub struct ThemeCatalog {
    themes: Vec<Theme>,
    /// Files that were skipped, with the reason.
    pub problems: Vec<String>,
}

impl ThemeCatalog {
    pub fn load(directory: &Path) -> Self {
        let mut catalog = Self {
            themes: Vec::new(),
            problems: Vec::new(),
        };
        for (id, text) in BUILT_IN {
            catalog.add(id, text);
        }
        // A missing directory only means the user has no themes yet.
        let files = fs::read_dir(directory).into_iter().flatten().flatten();
        for path in files.map(|entry| entry.path()) {
            let id = path.file_stem().and_then(|stem| stem.to_str());
            let is_toml = path
                .extension()
                .is_some_and(|extension| extension == "toml");
            if let (true, Some(id)) = (is_toml, id) {
                match fs::read_to_string(&path) {
                    Ok(text) => catalog.add(id, &text),
                    Err(error) => catalog.problems.push(format!("{id}: {error}")),
                }
            }
        }
        catalog
    }

    /// A user theme with a built-in id replaces the built-in one.
    fn add(&mut self, id: &str, text: &str) {
        match Theme::parse(id, text) {
            Ok(theme) => {
                self.themes.retain(|existing| existing.id != theme.id);
                self.themes.push(theme);
            }
            Err(error) => self.problems.push(format!("{id}: {error}")),
        }
    }

    pub fn all(&self) -> &[Theme] {
        &self.themes
    }

    pub fn get(&self, id: &str) -> Option<&Theme> {
        self.themes.iter().find(|theme| theme.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_user_theme_is_reported_and_does_not_hide_the_others() {
        let directory = tempfile::tempdir().unwrap();
        let mine = include_str!("../themes/airmail.toml").replace("Airmail", "Mine");
        fs::write(directory.path().join("mine.toml"), &mine).unwrap();
        let broken = mine.replace("#1f4fd1", "blue");
        fs::write(directory.path().join("broken.toml"), broken).unwrap();

        let catalog = ThemeCatalog::load(directory.path());

        assert_eq!(catalog.get("mine").unwrap().name, "Mine");
        assert_eq!(catalog.all().len(), BUILT_IN.len() + 1);
        assert_eq!(catalog.problems.len(), 1);
        assert!(catalog.problems[0].contains("\"blue\""));
    }
}
