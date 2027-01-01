use gpui::{Hsla, Length, Styled, Svg, svg};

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
    Addresses => "at-sign",
    Back => "arrow-left",
    Alert => "circle-alert",
    ArrowLeft => "arrow-left",
    Archive => "archive",
    Bell => "bell-off",
    Bold => "bold",
    Bookmark => "bookmark",
    Check => "check",
    Calendar => "calendar-clock",
    ChevronDown => "chevron-down",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Clock => "clock",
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
    Eye => "eye",
    Enlarge => "maximize-2",
    Folder => "folder",
    FolderInput => "folder-input",
    History => "history",
    Hourglass => "hourglass",
    Image => "image",
    Infrastructure => "server",
    Info => "info",
    Import => "import",
    Inbox => "inbox",
    Key => "key",
    Languages => "languages",
    Layers => "layers",
    Link => "link",
    List => "list",
    ListNumbered => "list-ordered",
    Lock => "lock",
    LogoCorner => "logo-corner",
    LogoFlap => "logo-flap",
    LogoPaper => "logo-paper",
    Mail => "mail",
    Mailboxes => "mails",
    MailOpen => "mail-open",
    Maximize => "square",
    Megaphone => "megaphone",
    Messages => "messages-square",
    Minimize => "minus",
    Money => "landmark",
    More => "ellipsis",
    Newspaper => "newspaper",
    NotSpam => "shield-check",
    Paperclip => "paperclip",
    Plus => "plus",
    Panel => "panel-left",
    Postmark => "postmark",
    PostmarkArc => "postmark-arc",
    Question => "circle-question-mark",
    Quote => "text-quote",
    Refresh => "refresh-cw",
    Reply => "reply",
    ReplyAll => "reply-all",
    Forward => "forward",
    Rows => "rows-3",
    Search => "search",
    Send => "send",
    Settings => "settings",
    Spam => "shield-alert",
    Sparkles => "sparkles",
    Stamp => "stamp",
    StampStruck => "stamp-struck",
    StampLarge => "stamp-large",
    StampLargeRim => "stamp-large-rim",
    Star => "star",
    Text => "text-align-start",
    Train => "train-front",
    Trash => "trash-2",
    UserPlus => "user-plus",
    Users => "users",
    Warning => "triangle-alert",
    WordmarkFace => "wordmark-face",
    WordmarkSide => "wordmark-side",
}

pub fn icon(name: IconName, size: impl Into<Length>, color: Hsla) -> Svg {
    let size: Length = size.into();
    svg()
        .path(name.path())
        .size(size)
        .flex_none()
        .text_color(color)
}
