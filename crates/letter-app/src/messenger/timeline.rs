use chrono::Local;
use letter_mail::Message;

/// What precedes a bubble: a new day, a new subject, or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BubbleContext {
    pub starts_day: bool,
    pub shows_subject: bool,
}

impl BubbleContext {
    /// Mail has subjects and chats do not, so a subject is shown only where it
    /// changes. Replies keep the subject of their thread.
    pub fn new(previous: Option<&Message>, message: &Message) -> Self {
        let day = |message: &Message| message.sent_at.with_timezone(&Local).date_naive();
        Self {
            starts_day: previous.is_none_or(|previous| day(previous) != day(message)),
            shows_subject: !message.subject.is_empty()
                && previous.is_none_or(|previous| previous.thread_key != message.thread_key),
        }
    }
}
