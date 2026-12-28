//! Shortcuts that differ between macOS and the other systems.

/// The main shortcut key: Command on macOS, Ctrl elsewhere.
macro_rules! main_key {
    ($keys:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $keys)
        } else {
            concat!("ctrl-", $keys)
        }
    };
}

/// The key that moves by words: Option on macOS, Ctrl elsewhere.
macro_rules! word_key {
    ($keys:literal) => {
        if cfg!(target_os = "macos") {
            concat!("alt-", $keys)
        } else {
            concat!("ctrl-", $keys)
        }
    };
}

pub(crate) use {main_key, word_key};

/// How people read a shortcut with the main key: `Ctrl+N`, on macOS `⌘N`.
pub fn shortcut(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    }
}
