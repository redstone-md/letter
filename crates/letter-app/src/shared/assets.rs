use std::borrow::Cow;

use gpui::{App, AssetSource, Result, SharedString};
use rust_embed::RustEmbed;

/// The bundled typeface, so text looks the same on every system.
pub const FONT_FAMILY: &str = "Onest";

/// Icons and fonts compiled into the binary.
#[derive(RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
#[include = "fonts/*.ttf"]
pub struct Assets;

impl Assets {
    pub fn load_fonts(cx: &App) -> Result<()> {
        cx.text_system().add_fonts(Self::fonts().collect())
    }

    pub fn fonts() -> impl Iterator<Item = Cow<'static, [u8]>> {
        Self::iter()
            .filter(|path| path.starts_with("fonts/"))
            .filter_map(|path| Self::get(&path))
            .map(|file| file.data)
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get(path).map(|file| file.data))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|asset| asset.starts_with(path))
            .map(|asset| SharedString::from(asset.into_owned()))
            .collect())
    }
}
