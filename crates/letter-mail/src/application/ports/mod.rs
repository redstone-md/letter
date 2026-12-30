//! What `letter-mail` needs from outside. `letter-work` implements the traits
//! on `work.db`; tests implement them in memory.
//!
//! All of them block for the time of a query and may be called from several
//! threads.

pub mod drafts;
pub mod jobs;
pub mod outbox;
pub mod people;
pub mod sync;
pub mod unsubscribing;
