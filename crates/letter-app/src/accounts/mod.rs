//! First run, adding accounts, import from other mail clients, and how the
//! mailboxes are.

mod account_form;
mod account_stamp;
mod addresses;
mod browser;
#[cfg(test)]
mod browser_tests;
mod browser_view;
mod details;
mod filling;
mod form_card;
mod form_card_view;
mod form_page;
mod health_page;
mod health_row;
mod health_words;
mod hosting;
mod import_candidate;
mod import_fault;
mod import_list;
mod import_moving;
mod import_run;
mod import_secrets;
mod import_sign_in;
mod import_skipped;
#[cfg(test)]
mod import_tests;
mod import_view;
mod import_words;
mod own_login;
mod password;
mod provider_choice;
mod refused;
mod remedy;
mod removal;
mod renewal;
mod servers;
mod signatures;
mod space_words;
mod waiting;

pub use account_form::AccountForm;
pub use account_stamp::{account_stamp, short_address};
pub use browser::service_name;
pub use form_card::Joined;
pub use health_page::HealthPage;
pub use health_words::{
    checking, failure_words, fault_line, last_check, reason_words, state_words, summary,
    summary_parts,
};
pub use import_list::ImportList;
pub use import_moving::{Found, Move};
pub use import_skipped::NotTaken;
pub use provider_choice::{OWN_DOMAIN, ProviderChoice, TILES};
pub use refused::USUAL_CHECKS;
pub use remedy::Remedy;
pub use space_words::full_line;
pub use waiting::waiting_buttons;
