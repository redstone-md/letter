use gpui::{Hsla, Pixels, Styled, Svg, svg};

macro_rules! icons {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        /// An icon from `assets/icons`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum IconName { $($variant),+ }

        impl IconName {
            fn path(self) -> &'static str {
                match self { $(Self::$variant => concat!("icons/", $file, ".svg")),+ }
            }
        }
    };
}

icons! {
    Alert => "circle-alert",
    Archive => "archive",
    Check => "check",
    Close => "x",
    Compose => "pen-line",
    Copy => "copy",
    Draft => "file-pen",
    Folder => "folder",
    Import => "import",
    Inbox => "inbox",
    Mail => "mail",
    Messages => "messages-square",
    NotSpam => "shield-check",
    Paperclip => "paperclip",
    Plus => "plus",
    Refresh => "refresh-cw",
    Search => "search",
    Send => "send",
    Settings => "settings",
    Spam => "shield-alert",
    Sparkles => "sparkles",
    Stamp => "stamp",
    Star => "star",
    Trash => "trash-2",
}

pub fn icon(name: IconName, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(name.path())
        .size(size)
        .flex_none()
        .text_color(color)
}
