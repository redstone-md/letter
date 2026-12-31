//! Real configuration layouts of the supported clients.

use std::fs;

use letter_accounts::Security;
use letter_import::{MailClientImporter, MailspringImporter, ThunderbirdImporter};

const PREFS: &str = r#"
user_pref("mail.accountmanager.accounts", "account1,account2,account3");
user_pref("mail.account.account1.identities", "id1");
user_pref("mail.account.account1.server", "server1");
user_pref("mail.account.account2.server", "server2");
user_pref("mail.account.account3.identities", "id3");
user_pref("mail.account.account3.server", "server3");
user_pref("mail.identity.id1.fullName", "Анна \"Энн\" К");
user_pref("mail.identity.id1.useremail", "ann@example.com");
user_pref("mail.identity.id1.smtpServer", "smtp1");
user_pref("mail.identity.id1.htmlSigText", "Анна");
user_pref("mail.identity.id3.useremail", "old@example.com");
user_pref("mail.server.server1.type", "imap");
user_pref("mail.server.server1.hostname", "imap.example.com");
user_pref("mail.server.server1.port", 993);
user_pref("mail.server.server1.socketType", 3);
user_pref("mail.server.server1.userName", "ann");
user_pref("mail.server.server2.type", "none");
user_pref("mail.server.server2.hostname", "Local Folders");
user_pref("mail.server.server3.type", "imap");
user_pref("mail.server.server3.hostname", "mail.example.com");
user_pref("mail.server.server3.socketType", 0);
user_pref("mail.smtpserver.smtp1.hostname", "smtp.example.com");
user_pref("mail.smtpserver.smtp1.try_ssl", 2);
user_pref("mail.smtpserver.smtp1.username", "ann");
"#;

#[test]
fn imports_the_thunderbird_profile_in_use() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("Profiles/new.default-release");
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("prefs.js"), PREFS).unwrap();
    fs::write(
        root.path().join("profiles.ini"),
        "[Profile0]\nPath=Profiles/old.default\nDefault=1\n\n\
         [InstallABC]\nDefault=Profiles/new.default-release\n",
    )
    .unwrap();

    let imported = ThunderbirdImporter::from_root(root.path())
        .import()
        .unwrap()
        .expect("a profile");

    let [account] = imported.accounts.as_slice() else {
        panic!("expected one account, got {:?}", imported.accounts);
    };
    assert_eq!(account.name, "Анна \"Энн\" К");
    assert_eq!(account.signature, "Анна");
    assert_eq!(account.imap.security, Security::Tls);
    assert_eq!(account.imap.username, "ann");
    assert_eq!(
        (account.smtp.port, account.smtp.security),
        (587, Security::StartTls)
    );
    // The account without encryption is reported, not silently weakened.
    assert_eq!(imported.skipped.len(), 1);
}

#[test]
fn imports_mailspring_accounts() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("config.json");
    fs::write(
        &config,
        r#"{"*": {"core": {}, "accounts": [{
            "id": "1", "name": "Bob", "provider": "imap", "emailAddress": "bob@example.com",
            "settings": {
                "imap_host": "imap.example.com", "imap_port": 993, "imap_username": "bob",
                "imap_security": "SSL / TLS", "imap_allow_insecure_ssl": false,
                "smtp_host": "smtp.example.com", "smtp_port": 587, "smtp_username": "bob",
                "smtp_security": "STARTTLS", "smtp_allow_insecure_ssl": false
            }}]}}"#,
    )
    .unwrap();

    let imported = MailspringImporter::from_config(&config)
        .import()
        .unwrap()
        .expect("a configuration");

    assert_eq!(imported.accounts.len(), 1);
    assert_eq!(imported.accounts[0].address, "bob@example.com");
    assert_eq!(imported.accounts[0].smtp.security, Security::StartTls);
}

/// A Mailspring `config.json` blob encrypted with Chromium's hard-coded "v10"
/// key (PBKDF2-HMAC-SHA1 of "peanuts"), which is what Letter uses on Linux when
/// the desktop keyring is not reachable. It holds an IMAP and an SMTP password
/// for bob@example.com and a refresh token that must not be taken.
#[cfg(all(unix, not(target_os = "macos")))]
const MAILSPRING_V10_CREDENTIALS: &[u8] = &[
    118, 49, 48, 166, 98, 92, 143, 26, 49, 115, 254, 70, 134, 34, 138, 13, 96, 141, 238, 33, 235,
    60, 98, 247, 172, 108, 82, 73, 20, 223, 128, 168, 111, 169, 128, 138, 193, 83, 214, 95, 210,
    35, 13, 69, 108, 37, 241, 25, 231, 39, 180, 118, 39, 154, 56, 131, 70, 182, 176, 134, 113, 216,
    175, 207, 164, 116, 9, 158, 182, 171, 163, 222, 68, 251, 222, 6, 225, 43, 6, 191, 66, 241, 49,
    234, 117, 66, 58, 181, 69, 64, 226, 113, 116, 32, 77, 169, 103, 209, 64, 0, 245, 4, 156, 8,
    102, 35, 107, 191, 255, 117, 150, 137, 253, 246, 94, 114, 62, 151, 73, 114, 61, 191, 251, 189,
    156, 115, 145, 240, 195, 133, 211, 86, 167, 39, 100, 109, 51, 175, 180, 174, 194, 102, 89, 124,
    124, 46, 43,
];

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn reads_mailspring_passwords_into_secrets() {
    use letter_accounts::AccountId;
    use letter_import::MailClientImporter;
    use secrecy::ExposeSecret;
    use serde_json::json;

    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("config.json");
    let bytes: Vec<i64> = MAILSPRING_V10_CREDENTIALS
        .iter()
        .map(|b| i64::from(*b))
        .collect();
    let document = json!({"*": {"accounts": [], "credentials": {"type": "Buffer", "data": bytes}}});
    fs::write(&config, serde_json::to_vec(&document).unwrap()).unwrap();

    let found = MailspringImporter::from_config(&config)
        .read_secrets()
        .expect("passwords read");

    let account = AccountId::from_address("bob@example.com");
    let secret = found
        .secrets
        .iter()
        .find(|s| s.account == account)
        .expect("an account");
    assert_eq!(
        secret.imap.as_ref().map(ExposeSecret::expose_secret),
        Some("imap-secret-1")
    );
    assert_eq!(
        secret.smtp.as_ref().map(ExposeSecret::expose_secret),
        Some("smtp-secret-2")
    );
    assert_eq!(
        found
            .password_for(&account)
            .map(ExposeSecret::expose_secret),
        Some("imap-secret-1")
    );
}
