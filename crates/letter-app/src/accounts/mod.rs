//! First run, adding accounts, import from other mail clients, and how the
//! mailboxes are.

mod account_form;
mod account_stamp;
mod addresses;
mod browser;
mod details;
mod health_page;
mod health_row;
mod health_words;
mod hosting;
mod import_list;
mod import_run;
mod import_view;
mod password;
mod provider_choice;
mod removal;
mod signatures;
mod renewal;

pub use account_form::AccountForm;
pub use account_stamp::{account_stamp, short_address};
pub use health_page::HealthPage;
pub use health_words::{failure_words, fault_line, last_check, summary, summary_parts};
