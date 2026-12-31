//! Shared kernel: application paths, file-backed configuration, and the words
//! about mail that several crates use.
//!
//! `mail` exists so that `letter-mail` and `letter-attention` can speak about
//! the same message without knowing each other. Only plain values belong there.

mod access;
mod busy_file;
mod folding;
mod mail;
mod network;
mod paths;
mod port_error;
mod toml_file;

pub use access::{AccessDay, AccessLog, AccessUse};
pub use busy_file::past_readers;
pub use folding::fold;
pub use mail::{
    account_id::AccountId,
    address::Address,
    address_pattern::AddressPattern,
    arrival::{Arrival, ArrivalSource},
    calendar::{Attendance, CalendarMethod, CalendarPart, CalendarTime, MeetingNote},
    content::{Attachment, BulkMarks, DeliveryFailure, FileText, Gap, MessageContent, Protection},
    content_mark::ContentMark,
    fact_record::FactRecord,
    mail_kind::MailKind,
    message_key::MessageKey,
    place::Place,
    public_provider::is_public_provider,
    signs::{is_invisible, shapes_letters},
    standing::Standing,
    text::{Alternative, AlternativeKind, Link, Section, SectionKind, SourceRange, TextPart},
    trace::{Hop, SignatureCheck, SignatureVerdict, TraceLine},
};
pub use network::is_public_address;
pub use paths::{AppPaths, PathsError};
pub use port_error::PortError;
pub use toml_file::{Loaded, StorageError, TomlFile};
