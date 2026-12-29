//! What becomes of settings and accounts that come from elsewhere. Nothing that
//! was chosen on this computer is lost, and nothing opens the mail to others,
//! or changes whom Letter trusts, without a question.

use letter_accounts::{Account, OwnAddress};
use letter_core::AccountId;
use letter_settings::{ModuleSettings, Settings, SignInSettings};

use crate::infrastructure::merge::OrganisationAccess;

/// What the user answers before an import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportChoices {
    /// The preferences of the file take the place of those here.
    pub settings: bool,
    /// Also what `ImportPreview::access` names. It lets other programs read
    /// mail or changes whom Letter trusts, so it is never ticked for the user.
    pub access: bool,
}

/// Something in the file that lets others read mail, or that changes whom
/// Letter trusts, writes as or asks. Without consent it stays as it is here.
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
    /// Pictures from the network are shown in every mail.
    Pictures,
    /// They are shown in mail of this sender.
    PicturesOf(String),
    /// Accounts sign in through another registration of Letter at a service.
    SignIn { microsoft: String, google: String },
    /// Mail to this address or `*@domain` counts as mail to the user, and
    /// Letter writes from it.
    OwnAddress { account: AccountId, pattern: String },
    /// Letter believes this address what it forwards.
    Forwarder { account: AccountId, address: String },
    /// This text stands under every new letter of an account that has none.
    Signature { account: AccountId, text: String },
    /// What the user said about an organisation over there.
    Organisation(OrganisationAccess),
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
    if file.pictures.show_always && !here.pictures.show_always {
        found.push(Access::Pictures);
    }
    let trusted = &file.pictures.trusted_senders;
    let trusted = trusted.difference(&here.pictures.trusted_senders);
    found.extend(trusted.cloned().map(Access::PicturesOf));
    if brings_sign_in(file, here) {
        found.push(Access::SignIn {
            microsoft: file.sign_in.microsoft_client_id.clone(),
            google: file.sign_in.google_client_id.clone(),
        });
    }
    found
}

/// One that was made here stays in any case.
fn brings_sign_in(file: &Settings, here: &Settings) -> bool {
    here.sign_in == SignInSettings::default() && file.sign_in != here.sign_in
}

/// What the file would add to accounts that are here.
pub(super) fn account_access(file: &[Account], here: &[Account]) -> Vec<Access> {
    let mut found = Vec::new();
    for (known, account) in pairs(here, file) {
        let id = || known.id.clone();
        if known.signature.is_empty() && !account.signature.is_empty() {
            found.push(Access::Signature {
                account: id(),
                text: account.signature.clone(),
            });
        }
        found.extend(new_addresses(known, account).map(|own| Access::OwnAddress {
            account: id(),
            pattern: own.pattern.to_string(),
        }));
        let forwarders = account.forwarders.iter();
        let forwarders = forwarders.filter(|address| !known.forwarders.contains(address));
        found.extend(forwarders.map(|address| Access::Forwarder {
            account: id(),
            address: address.clone(),
        }));
    }
    found
}

fn pairs<'a>(
    here: &'a [Account],
    file: &'a [Account],
) -> impl Iterator<Item = (&'a Account, &'a Account)> {
    let known = |account: &'a Account| here.iter().find(|known| known.id == account.id);
    file.iter()
        .filter_map(move |account| Some((known(account)?, account)))
}

fn new_addresses<'a>(here: &'a Account, file: &'a Account) -> impl Iterator<Item = &'a OwnAddress> {
    file.addresses.iter().filter(|own| {
        let mut known = here.addresses.iter();
        let mut declined = here.declined_addresses.iter();
        !known.any(|known| known.pattern == own.pattern)
            && !declined.any(|declined| own.pattern.matches(declined))
    })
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
        next
    } else {
        here.clone()
    };
    next.mcp_server = here.mcp_server;
    next.programs.clone_from(&here.programs);
    next.modules.clone_from(&here.modules);
    next.pictures.clone_from(&here.pictures);
    next.sign_in.clone_from(&here.sign_in);
    if choices.access {
        next.pictures.show_always |= file.pictures.show_always;
        let trusted = file.pictures.trusted_senders.iter().cloned();
        next.pictures.trusted_senders.extend(trusted);
        if brings_sign_in(file, here) {
            next.sign_in.clone_from(&file.sign_in);
        }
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

/// Adds the new ones. One that is here keeps its servers and its sign-in. With
/// the consent of the user it gets what `account_access` named.
pub(super) fn add_accounts(here: &mut Vec<Account>, file: &[Account], has_consent: bool) {
    for account in file {
        match here.iter_mut().find(|known| known.id == account.id) {
            Some(known) => {
                if has_consent {
                    complete(known, account);
                }
                // To ask less often widens nothing.
                add_missing(&mut known.declined_addresses, &account.declined_addresses);
            }
            None => here.push(account.clone()),
        }
    }
}

fn complete(here: &mut Account, file: &Account) {
    if here.signature.is_empty() {
        here.signature.clone_from(&file.signature);
    }
    let new: Vec<OwnAddress> = new_addresses(here, file).cloned().collect();
    here.addresses.extend(new);
    add_missing(&mut here.forwarders, &file.forwarders);
}

fn add_missing(here: &mut Vec<String>, file: &[String]) {
    for entry in file {
        if !here.contains(entry) {
            here.push(entry.clone());
        }
    }
}
