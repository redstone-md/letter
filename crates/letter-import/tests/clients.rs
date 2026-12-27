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
