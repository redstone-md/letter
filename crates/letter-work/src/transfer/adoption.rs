//! What becomes of settings and accounts that come from elsewhere. Nothing that
//! was chosen on this computer is lost, and nothing opens the mail to others
//! without a question.

use letter_accounts::Account;
use letter_core::AccountId;
use letter_settings::{ModuleSettings, Settings, SignInSettings};

/// What the user answers before an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportChoices {
    /// The preferences of the file take the place of those here.
    pub settings: bool,
    /// Also what `ImportPreview::access` names. It lets other programs read
    /// mail, so it is never ticked for the user.
    pub access: bool,
}

/// Something in the settings of the file that lets others read mail and is not
/// allowed here yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    /// AI programs may ask Letter for mail.
    Server,
    /// They may read this account.
    Account(String),
    /// They also get mail with codes and about sign-ins.
    SecurityMail,
    /// This module runs and gets mail.
    Module(String),
}

/// All that the file would allow beyond what is allowed here.
pub(super) fn access(file: &Settings, here: &Settings) -> Vec<Access> {
    let mut found = Vec::new();
    if file.mcp_server && !here.mcp_server {
        found.push(Access::Server);
    }
    let accounts = file.programs.accounts.iter();
    let accounts = accounts.filter(|account| !here.programs.may_read(account));
    found.extend(accounts.cloned().map(Access::Account));
    if file.programs.security_mail && !here.programs.security_mail {
        found.push(Access::SecurityMail);
    }
    let modules = file.modules.enabled.difference(&here.modules.enabled);
    found.extend(modules.cloned().map(Access::Module));
    found
}

/// The settings to use from now on, or `None` when they stay.
pub(super) fn settings(
    file: &Settings,
    here: &Settings,
    choices: ImportChoices,
) -> Option<Settings> {
    let mut next = if choices.settings {
        let mut next = file.clone();
        next.start.first_look = here.start.first_look;
        next.data.clone_from(&here.data);
        // Whom this computer asks for new versions was answered here.
        next.updates.clone_from(&here.updates);
        if here.sign_in != SignInSettings::default() {
            next.sign_in.clone_from(&here.sign_in);
        }
        next
    } else {
        here.clone()
    };
    next.mcp_server = here.mcp_server;
    next.programs.clone_from(&here.programs);
    next.modules.clone_from(&here.modules);
    if choices.access {
        next.mcp_server |= file.mcp_server;
        next.programs.security_mail |= file.programs.security_mail;
        for account in &file.programs.accounts {
            next.programs.let_read(account, true);
        }
        add_modules(&mut next.modules, &file.modules);
    }
    (next != *here).then_some(next)
}

/// An option says where a module sends mail, so it comes only with the consent
/// for its module, and never over one that was made here.
fn add_modules(here: &mut ModuleSettings, file: &ModuleSettings) {
    here.enabled.extend(file.enabled.iter().cloned());
    for (module, options) in &file.options {
        let own = here.options.entry(module.clone()).or_default();
        for (name, value) in options {
            own.entry(name.clone()).or_insert_with(|| value.clone());
        }
    }
}

/// Accounts of the file that are not here; each needs a sign-in.
pub(super) fn new_accounts(file: &[Account], here: &[Account]) -> Vec<Account> {
    let is_new = |account: &&Account| !here.iter().any(|known| known.id == account.id);
    file.iter().filter(is_new).cloned().collect()
}

pub(super) fn known_accounts(file: &[Account], here: &[Account]) -> Vec<AccountId> {
    let known = file.iter().map(|account| account.id.clone());
    known
        .filter(|id| here.iter().any(|account| account.id == *id))
        .collect()
}

/// Adds the new ones. One that is here keeps its servers and its sign-in, and
/// gets only what it does not have.
pub(super) fn add_accounts(here: &mut Vec<Account>, file: &[Account]) {
    for account in file {
        match here.iter_mut().find(|known| known.id == account.id) {
            Some(known) => complete(known, account),
            None => here.push(account.clone()),
        }
    }
}

fn complete(here: &mut Account, file: &Account) {
    if here.signature.is_empty() {
        here.signature.clone_from(&file.signature);
    }
    for own in &file.addresses {
        let is_known = here
            .addresses
            .iter()
            .any(|known| known.pattern == own.pattern);
        let is_declined = here
            .declined_addresses
            .iter()
            .any(|declined| own.pattern.matches(declined));
        if !is_known && !is_declined {
            here.addresses.push(own.clone());
        }
    }
    add_missing(&mut here.declined_addresses, &file.declined_addresses);
    add_missing(&mut here.forwarders, &file.forwarders);
}

fn add_missing(here: &mut Vec<String>, file: &[String]) {
    for entry in file {
        if !here.contains(entry) {
            here.push(entry.clone());
        }
    }
}
