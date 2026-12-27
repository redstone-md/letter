use crate::domain::message::IncomingMessage;

/// Port through which synchronisation asks for a spam verdict.
pub trait MessageFilter: Send + Sync {
    /// From 0 (wanted) to 1 (spam).
    fn score(&self, message: &IncomingMessage) -> f32;
}

/// Trusts every message.
#[derive(Debug, Default, Clone, Copy)]
pub struct AcceptAll;

impl MessageFilter for AcceptAll {
    fn score(&self, _message: &IncomingMessage) -> f32 {
        0.0
    }
}
