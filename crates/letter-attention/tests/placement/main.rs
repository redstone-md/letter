//! Placement through the public interface, with hand-made words and senders and
//! stores in memory. All mail is invented.

mod addresses;
mod cases;
mod closing;
mod decisions;
mod figures;
#[path = "../memory/history.rs"]
mod history;
mod invitations;
mod late_mail;
#[path = "../memory/ledger.rs"]
mod ledger;
mod mail;
mod raise_rules;
mod read_again;
mod release;
mod second_opinion;
mod secrets;
mod sender_table;
mod settling;
mod texts;
mod waiting;
mod world;
