//! Real configuration layouts of the supported clients.

use std::{fs, path::Path};

use letter_accounts::{Passwords, Security};
use letter_import::{
    MailClientImporter, MailspringImporter, SecretReadError, SkipReason, SkippedAccount,
    ThunderbirdImporter,
};
use rusqlite::Connection;
use secrecy::ExposeSecret;
use serde_json::{Value, json};

const PREFS: &str = r#"
user_pref("mail.accountmanager.accounts", "account1,account2,account3,account4");
user_pref("mail.account.account1.identities", "id1");
user_pref("mail.account.account1.server", "server1");
user_pref("mail.account.account2.server", "server2");
user_pref("mail.account.account3.identities", "id3");
user_pref("mail.account.account3.server", "server3");
user_pref("mail.account.account4.identities", "id4");
user_pref("mail.account.account4.server", "server4");
user_pref("mail.identity.id1.fullName", "Анна \"Энн\" К");
user_pref("mail.identity.id1.useremail", "ann@example.com");
user_pref("mail.identity.id1.smtpServer", "smtp1");
user_pref("mail.identity.id1.htmlSigText", "Анна");
user_pref("mail.identity.id3.useremail", "old@example.com");
user_pref("mail.identity.id4.useremail", "post@example.com");
user_pref("mail.server.server4.type", "pop3");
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

fn thunderbird_profile(root: &Path) -> std::path::PathBuf {
    let profile = root.join("Profiles/new.default-release");
    fs::create_dir_all(&profile).expect("a test profile");
    fs::write(profile.join("prefs.js"), PREFS).expect("a test profile");
    fs::write(
        root.join("profiles.ini"),
        "[Profile0]\nPath=Profiles/old.default\nDefault=1\n\n\
         [InstallABC]\nDefault=Profiles/new.default-release\n",
    )
    .expect("a test profile");
    profile
}

fn shown(passwords: Option<Passwords>) -> (String, Option<String>) {
    let passwords = passwords.expect("passwords");
    let sending = passwords.sending().map(|it| it.expose_secret().to_owned());
    (passwords.receiving.expose_secret().to_owned(), sending)
}

#[test]
fn imports_the_thunderbird_profile_in_use() {
    let root = tempfile::tempdir().expect("a test profile");
    thunderbird_profile(root.path());

    let imported = ThunderbirdImporter::from_root(root.path())
        .import()
        .expect("a test profile")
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
    // Neither is left out without a word.
    let skipped = |name: &str, reason| SkippedAccount {
        name: name.into(),
        reason,
    };
    assert_eq!(
        imported.skipped,
        [
            skipped("old@example.com", SkipReason::Unencrypted),
            skipped("post@example.com", SkipReason::Pop3),
        ]
    );
    assert!(imported.with_password.is_empty());
}

/// Writes the rows that a real NSS 3.98 wrote for invented passwords.
fn save_logins(profile: &Path, which: &str) {
    let all: Value =
        serde_json::from_str(include_str!("data/thunderbird.json")).expect("a test profile");
    let saved = &all[which];
    let logins = json!({"nextId": 4, "logins": saved["logins"]});
    fs::write(profile.join("logins.json"), logins.to_string()).expect("a test profile");
    let database = Connection::open(profile.join("key4.db")).expect("a test profile");
    let text = |value: &Value| value.as_str().expect("a test profile").to_owned();
    database
        .execute_batch(&format!(
            "CREATE TABLE metaData (id PRIMARY KEY UNIQUE ON CONFLICT REPLACE, item1, item2);
             CREATE TABLE nssPrivate (id PRIMARY KEY UNIQUE ON CONFLICT ABORT, a11, a102);
             INSERT INTO metaData VALUES ('password', x'{}', x'{}');
             INSERT INTO nssPrivate VALUES (1, x'{}', x'{}');",
            text(&saved["salt"]),
            text(&saved["check"]),
            text(&saved["keys"][0][0]),
            text(&saved["keys"][0][1]),
        ))
        .expect("a test profile");
}

#[test]
fn thunderbird_gives_its_passwords_to_who_may_have_them() {
    let wanted = ("imap-secret-1".to_owned(), Some("smtp-secret-2".to_owned()));
    for (which, primary) in [("open", ""), ("locked", "hunter-primary")] {
        let root = tempfile::tempdir().unwrap();
        save_logins(&thunderbird_profile(root.path()), which);
        let importer = ThunderbirdImporter::from_root(root.path());

        let imported = importer.import().unwrap().expect("a profile");
        let ann = &imported.accounts[0];
        assert!(imported.with_password.contains(&ann.id));
        assert_eq!(imported.asks_primary, which == "locked");

        let secrets = importer.read_secrets(&primary.into()).expect("passwords");
        assert_eq!(shown(secrets.passwords_for(ann)), wanted);
        // Another user of the same server has saved nothing.
        let mut other = ann.clone();
        other.id = letter_accounts::AccountId::from_address("eva@example.com");
        assert!(secrets.passwords_for(&other).is_none());

        let wrong = importer.read_secrets(&"another".into());
        let is_refused = matches!(wrong, Err(SecretReadError::PrimaryPassword));
        assert_eq!(is_refused, which == "locked");
    }
}

#[test]
fn a_damaged_thunderbird_store_is_no_panic() {
    let root = tempfile::tempdir().unwrap();
    let profile = thunderbird_profile(root.path());
    save_logins(&profile, "open");
    fs::write(profile.join("key4.db"), b"SQLite format 3\0 and nothing").unwrap();
    let importer = ThunderbirdImporter::from_root(root.path());
    let imported = importer.import().unwrap().expect("a profile");
    assert!(imported.with_password.is_empty());
    assert!(importer.read_secrets(&"".into()).is_err());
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
            }},
            {"id": "2", "provider": "imap", "emailAddress": "broken@example.com",
             "settings": {"imap_host": "imap.example.com", "imap_port": "993"}}
            ]}}"#,
    )
    .unwrap();

    let imported = MailspringImporter::from_config(&config)
        .import()
        .unwrap()
        .expect("a configuration");

    assert_eq!(imported.accounts.len(), 1);
    assert_eq!(imported.accounts[0].address, "bob@example.com");
    assert_eq!(imported.accounts[0].smtp.security, Security::StartTls);
    // A damaged entry keeps only itself back.
    let broken = SkippedAccount {
        name: "broken@example.com".into(),
        reason: SkipReason::Unusable,
    };
    assert_eq!(imported.skipped, [broken]);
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
fn mailspring_promises_only_the_passwords_that_it_has() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("config.json");
    let account = |address: &str, provider: &str| {
        json!({"emailAddress": address, "provider": provider, "settings": {
            "imap_host": "imap.example.com", "imap_port": 993, "imap_username": address,
            "imap_security": "SSL / TLS", "smtp_host": "smtp.example.com", "smtp_port": 465,
            "smtp_username": address, "smtp_security": "SSL / TLS"}})
    };
    let import = |blob: &[u8]| {
        let accounts = [
            account("bob@example.com", "imap"),
            account("eva@example.com", "gmail"),
        ];
        let credentials = json!({"type": "Buffer", "data": blob});
        let document = json!({"*": {"accounts": accounts, "credentials": credentials}});
        fs::write(&config, document.to_string()).unwrap();
        let importer = MailspringImporter::from_config(&config);
        (
            importer.import().unwrap().expect("accounts"),
            importer.read_secrets(&"".into()),
        )
    };

    let (imported, secrets) = import(MAILSPRING_V10_CREDENTIALS);
    let [bob, eva] = imported.accounts.as_slice() else {
        panic!("two accounts");
    };
    // The other one signed in on the page of its service.
    assert_eq!(imported.with_password, [bob.id.clone()].into());
    let secrets = secrets.expect("passwords");
    assert_eq!(
        shown(secrets.passwords_for(bob)),
        ("imap-secret-1".into(), Some("smtp-secret-2".into()))
    );
    assert!(secrets.passwords_for(eva).is_none());

    // Sealed with a key that lies in the keyring of the desktop.
    let (imported, secrets) = import(b"v11 0123456789abcdef");
    assert!(imported.with_password.is_empty());
    assert!(matches!(secrets, Err(SecretReadError::Unsupported(_))));
}
