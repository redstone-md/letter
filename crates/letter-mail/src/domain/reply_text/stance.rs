use letter_core::MessageContent;

const FORWARD_PREFIXES: &[&str] = &[
    "fwd:",
    "fw:",
    "wg:",
    "пересл:",
    "переслано:",
    "переслано :",
    "přep:",
    "přeposláno:",
    "pd:",
    "továbbítás:",
];

const REPLY_PREFIXES: &[&str] = &[
    "re:",
    "re[",
    "aw:",
    "odp:",
    "sv:",
    "отв:",
    "ответ:",
    "відп:",
    "відповідь:",
];

/// How a message relates to an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stance {
    /// Nothing says that it answers or passes on another message, so a copied
    /// head inside it is something the sender wants to be read.
    New,
    Reply,
    Forward,
}

impl Stance {
    pub fn of(content: &MessageContent) -> Self {
        let start: String = content.subject.trim_start().chars().take(16).collect();
        let start = start.to_lowercase();
        let begins = |prefixes: &[&str]| prefixes.iter().any(|prefix| start.starts_with(prefix));
        if begins(FORWARD_PREFIXES) {
            Self::Forward
        } else if begins(REPLY_PREFIXES)
            || content.in_reply_to.is_some()
            || !content.references.is_empty()
        {
            Self::Reply
        } else {
            Self::New
        }
    }
}
