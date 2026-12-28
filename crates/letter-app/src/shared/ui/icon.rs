use gpui::{Hsla, Pixels, Styled, Svg, Transformation, size, svg};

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
    Back => "arrow-left",
    Alert => "circle-alert",
    Archive => "archive",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Close => "x",
    Columns => "columns-2",
    Compose => "pen-line",
    Copy => "copy",
    Download => "download",
    Draft => "file-pen",
    Design => "palette",
    ExternalLink => "external-link",
    FileArchive => "file-archive",
    FileImage => "file-image",
    FileTable => "file-spreadsheet",
    FileText => "file-text",
    Folder => "folder",
    Image => "image",
    Import => "import",
    Inbox => "inbox",
    Mail => "mail",
    Messages => "messages-square",
    NotSpam => "shield-check",
    Paperclip => "paperclip",
    Plus => "plus",
    Panel => "panel-left",
    Refresh => "refresh-cw",
    Rows => "rows-3",
    Search => "search",
    Send => "send",
    Settings => "settings",
    Spam => "shield-alert",
    Sparkles => "sparkles",
    Stamp => "stamp",
    Star => "star",
    Text => "text-align-start",
    Trash => "trash-2",
}

pub fn icon(name: IconName, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(name.path())
        .size(size)
        .flex_none()
        .text_color(color)
}

/// Grows or shrinks an icon around its centre.
pub fn scaled(icon: Svg, factor: f32) -> Svg {
    icon.with_transformation(Transformation::scale(size(factor, factor)))
}
