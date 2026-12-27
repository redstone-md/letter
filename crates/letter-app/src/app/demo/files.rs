use letter_accounts::Account;
use letter_mail::{Address, AttachedFile, Draft, MailError, MimeComposer};

const DOCUMENT: &[u8] = include_bytes!("cover.pdf");
const PICTURE: &[u8] = include_bytes!("cover.png");

/// The source of a message with these files, or `None` when there are none.
pub(super) fn source(account: &str, names: &[&str]) -> Result<Option<Vec<u8>>, MailError> {
    let Some(account) = Account::from_address("Mira Sol", account)
        .ok()
        .filter(|_| !names.is_empty())
    else {
        return Ok(None);
    };
    let draft = Draft {
        to: vec![Address::new("", account.address.clone())],
        files: names
            .iter()
            .map(|name| AttachedFile {
                name: (*name).to_owned(),
                data: if name.ends_with(".png") {
                    PICTURE
                } else {
                    DOCUMENT
                }
                .to_vec(),
            })
            .collect(),
        ..Draft::default()
    };
    MimeComposer.compose(&account, &draft).map(Some)
}
