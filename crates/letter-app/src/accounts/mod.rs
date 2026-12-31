//! First run, adding accounts, import from other mail clients, and how the
//! mailboxes are.

mod account_form;
mod account_stamp;
mod addresses;
mod browser;
mod details;
mod filling;
mod health_page;
mod health_row;
mod health_words;
mod hosting;
mod import_fault;
mod import_list;
mod import_run;
mod import_view;
mod import_words;
mod own_login;
mod password;
mod provider_choice;
mod refused;
mod removal;
mod renewal;
mod servers;
mod signatures;
mod space_words;

pub use account_form::AccountForm;
pub use account_stamp::{account_stamp, short_address};
pub use health_page::HealthPage;
pub use health_words::{checking, failure_words, fault_line, last_check, summary, summary_parts};
pub use space_words::full_line;
