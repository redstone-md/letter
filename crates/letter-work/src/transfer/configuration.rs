//! Settings, accounts, themes and the spam filter as text of an export.

use std::{fs, io, path::Path};

use letter_accounts::{Account, OwnAddress, SignIn};
use letter_core::AccountId;
use letter_settings::{SavedReply, Settings, Theme};
use letter_spam::SpamModel;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
    error::TransferError,
    manifest::{MOST_THEMES, PartName},
    package::{Package, Source},
};

const MOST_ACCOUNTS: usize = 1000;

#[derive(Default, Serialize, Deserialize)]
struct Accounts {
    #[serde(default)]
    accounts: Vec<Account>,
}

#[derive(Default, Serialize, Deserialize)]
struct Replies {
    #[serde(default)]
    replies: Vec<SavedReply>,
}

/// What the file says beside `work.db`, read and found usable.
pub(super) struct Configuration {
    pub settings: Settings,
    pub accounts: Vec<Account>,
    /// As they were over there, with the paths of their files.
    pub replies: Vec<SavedReply>,
    /// `None` when nothing was learned.
    pub spam: Option<SpamModel>,
    /// The id and the text of each.
    pub themes: Vec<(String, String)>,
}

impl Configuration {
    pub fn read(package: &Package) -> Result<Self, TransferError> {
        let mut settings = None;
        let mut accounts = None;
        let mut replies = Replies::default();
        let mut spam = None;
        let mut themes = Vec::new();
        for (name, text) in &package.texts {
            match name {
                PartName::Settings => settings = Some(parse(name, text)?),
                PartName::Accounts => accounts = Some(parse::<Accounts>(name, text)?.accounts),
                PartName::Replies => replies = parse(name, text)?,
                PartName::SpamModel => spam = Some(parse(name, text)?),
                PartName::Theme(id) => {
                    Theme::parse(id, text).map_err(|error| wrong(name, &error.to_string()))?;
                    themes.push((id.clone(), text.clone()));
                }
                PartName::Work => {}
            }
        }
        let missing = || TransferError::Damaged("settings or accounts are missing".into());
        Ok(Self {
            settings: settings.ok_or_else(missing)?,
            accounts: usable(accounts.ok_or_else(missing)?)?,
            replies: replies.replies,
            spam: spam.filter(|spam| *spam != SpamModel::default()),
            themes,
        })
    }
}

fn parse<T: DeserializeOwned>(name: &PartName, text: &str) -> Result<T, TransferError> {
    toml::from_str(text).map_err(|error| wrong(name, error.message()))
}

fn wrong(name: &PartName, reason: &str) -> TransferError {
    TransferError::Damaged(format!("{}: {reason}", name.entry()))
}

/// The same demands as for an account that is typed in.
fn usable(mut accounts: Vec<Account>) -> Result<Vec<Account>, TransferError> {
    if accounts.len() > MOST_ACCOUNTS {
        return Err(TransferError::TooLarge);
    }
    let mut known = Vec::new();
    for account in &mut accounts {
        let checked = Account::new(
            &account.name,
            &account.address,
            account.imap.clone(),
            account.smtp.clone(),
        );
        let checked = checked.map_err(|error| wrong(&PartName::Accounts, &error.to_string()))?;
        if checked.id != account.id || known.contains(&account.id) {
            return Err(wrong(&PartName::Accounts, "an account under a wrong name"));
        }
        if !is_page_of_servers(account) {
            account.sign_in = checked.sign_in;
        }
        // `*@gmail.com` would make everybody there the owner.
        account
            .addresses
            .retain(|own| OwnAddress::new(&own.pattern.to_string()).is_ok());
        // Whose word counts about senders is learnt from the mailbox itself.
        account.result_servers.clear();
        account.writes_no_results = false;
        known.push(AccountId::clone(&account.id));
    }
    Ok(accounts)
}

/// Whoever signs in on the page of a service gets a key to the whole mailbox,
/// so it only ever goes to servers of that service.
fn is_page_of_servers(account: &Account) -> bool {
    const GOOGLE: &[&str] = &["gmail.com", "googlemail.com", "google.com"];
    let hosts = [&account.imap.host, &account.smtp.host];
    match account.sign_in {
        SignIn::Password => true,
        SignIn::Microsoft => hosts
            .iter()
            .all(|host| SignIn::for_server(host) == SignIn::Microsoft),
        SignIn::Google => hosts.iter().all(|host| {
            let host = host.to_lowercase();
            GOOGLE
                .iter()
                .any(|own| host == *own || host.ends_with(&format!(".{own}")))
        }),
    }
}

pub(super) fn settings_part(settings: &Settings) -> Result<(PartName, Source), TransferError> {
    Ok((PartName::Settings, written(settings)?))
}

pub(super) fn accounts_part(accounts: Vec<Account>) -> Result<(PartName, Source), TransferError> {
    Ok((PartName::Accounts, written(&Accounts { accounts })?))
}

pub(super) fn replies_part(replies: Vec<SavedReply>) -> Result<(PartName, Source), TransferError> {
    Ok((PartName::Replies, written(&Replies { replies })?))
}

pub(super) fn spam_part(model: &SpamModel) -> Result<(PartName, Source), TransferError> {
    Ok((PartName::SpamModel, written(model)?))
}

fn written(value: &impl Serialize) -> Result<Source, TransferError> {
    let text = toml::to_string(value).map_err(io::Error::other)?;
    Ok(Source::Text(text))
}

/// What goes into the file.
#[derive(Default)]
pub(super) struct Contents {
    pub parts: Vec<(PartName, Source)>,
    /// Themes that cannot go along: with a mistake inside, or under a name that
    /// another system would not take.
    pub left_out_themes: Vec<String>,
}

/// The user's own themes.
pub(super) fn theme_parts(folder: &Path) -> Result<Contents, TransferError> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Contents::default()),
        entries => entries?,
    };
    let mut parts = Vec::new();
    let mut left_out = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|ending| ending != "toml") {
            continue;
        }
        let id = path.file_stem().unwrap_or_default().to_string_lossy();
        let text = fs::read_to_string(&path).ok();
        let text = text.filter(|text| Theme::parse(&id, text).is_ok());
        let name = PartName::theme(&id);
        let fits = |name: &PartName, text: &String| text.len() as u64 <= name.largest();
        match name.zip(text).filter(|(name, text)| fits(name, text)) {
            Some((name, text)) => parts.push((name, Source::Text(text))),
            None => left_out.push(id.into_owned()),
        }
    }
    parts.sort_by(|(one, _), (other, _)| one.cmp(other));
    let too_many = parts.split_off(parts.len().min(MOST_THEMES));
    left_out.extend(too_many.iter().filter_map(|(name, _)| match name {
        PartName::Theme(id) => Some(id.clone()),
        _ => None,
    }));
    left_out.sort_unstable();
    Ok(Contents {
        parts,
        left_out_themes: left_out,
    })
}
