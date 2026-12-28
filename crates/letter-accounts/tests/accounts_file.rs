//! `accounts.toml` across versions: what an older build wrote must load.

use std::{fs, path::PathBuf};

use letter_accounts::{
    Account, AccountRepository, OwnAddress, SignIn, Stamp, StampColor, complete_stamps,
};

/// Written by the version before stamps and own addresses.
const OLD_FILE: &str = r#"
[[accounts]]
id = "ops.sol@example.com"
name = "Mira Sol"
address = "Ops.Sol@example.com"
signature = "Mira"

[accounts.imap]
host = "imap.example.com"
port = 993
security = "tls"
username = "ops"

[accounts.smtp]
host = "smtp.example.com"
port = 465
security = "tls"
username = "ops"

[[accounts]]
id = "ops@firm.example"
name = ""
address = "ops@firm.example"
sign_in = "microsoft"

[accounts.imap]
host = "imap.firm.example"
port = 993
security = "tls"
username = "ops@firm.example"

[accounts.smtp]
host = "smtp.firm.example"
port = 587
security = "start-tls"
username = "ops@firm.example"
"#;

fn file(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        fs::remove_file(&path).expect("the file of an earlier run goes");
    }
    path
}

fn names(accounts: &[Account]) -> Vec<&str> {
    accounts
        .iter()
        .map(|account| account.stamp.short_name())
        .collect()
}

#[test]
fn a_file_from_before_loads_and_gets_unique_stamps_that_stay() {
    let path = file("old.toml");
    fs::write(&path, OLD_FILE).expect("a file");
    let repository = AccountRepository::new(&path);

    let accounts = repository.list().expect("the old file loads");
    assert_eq!(accounts[0].address, "Ops.Sol@example.com");
    assert_eq!(accounts[0].signature, "Mira");
    assert!(accounts[0].addresses.is_empty() && accounts[0].result_servers.is_empty());
    assert!(!accounts[0].checks_signatures && !accounts[0].writes_no_results);
    assert_eq!(accounts[1].sign_in, SignIn::Microsoft);
    assert_eq!(names(&accounts), ["ops", "firm"]);
    assert_ne!(accounts[0].stamp.color(), accounts[1].stamp.color());

    repository.remove(&accounts[0].id).expect("removed");
    let left = repository.list().expect("the new file loads");
    assert_eq!(left, accounts[1..]);
}

#[test]
fn everything_chosen_and_learnt_survives_the_file_and_a_new_sign_in() {
    let repository = AccountRepository::new(file("choices.toml"));
    let mut account = Account::from_address("Mira Sol", "mira@example.com").expect("an account");
    let mut sales = OwnAddress::new("Sales@firm.example").expect("an address");
    sales.signature = Some(String::new());
    account.set_address(sales).expect("added");
    account
        .set_address(OwnAddress::new("*@shop.example").expect("a domain"))
        .expect("added");
    account.decline_address("team@firm.example");
    account.add_forwarder("old@uni.example").expect("added");
    account.result_servers = vec!["mx.example.com".into()];
    account.checks_signatures = true;
    account.stamp = Stamp::new("Mine", StampColor::ALL[4]).expect("a name");

    let stored = repository.save(account.clone()).expect("saved");
    assert_eq!(stored, account);
    assert_eq!(repository.list().expect("loads"), [account.clone()]);

    let again = Account::from_address("Mira", "mira@example.com").expect("an account");
    let mut expected = account.clone();
    expected.name = "Mira".into();
    assert_eq!(again.clone().with_choices_of(&account), expected);

    let mut moved = again;
    moved.imap.host = "mail.other.example".into();
    let moved = moved.with_choices_of(&account);
    assert!(
        moved.result_servers.is_empty(),
        "learnt about another server"
    );
    assert_eq!(moved.addresses, account.addresses);
}

#[test]
fn a_taken_short_name_changes_the_saved_account_and_not_the_other() {
    let repository = AccountRepository::new(file("taken.toml"));
    let account = |address| Account::from_address("", address).expect("an account");

    let first = repository
        .save(account("info@firm.example"))
        .expect("saved");
    assert_eq!(first.stamp.short_name(), "firm");

    let mut second = account("mira@example.com");
    second.stamp = Stamp::new("FIRM", StampColor::ALL[7]).expect("a name");
    let second = repository.save(second).expect("saved");
    assert_eq!(second.stamp.short_name(), "mira");
    assert_eq!(second.stamp.color(), StampColor::ALL[7]);

    assert_eq!(repository.list().expect("loads"), [first, second]);
}

#[test]
fn a_damaged_stamp_does_not_stop_the_accounts_from_loading() {
    let path = file("damaged.toml");
    let damaged = OLD_FILE.replacen(
        "[[accounts]]\nid = \"ops@",
        "[accounts.stamp]\nshort_name = \"much too long\"\ncolor = \"pink\"\n\n[[accounts]]\nid = \"ops@",
        1,
    );
    assert_ne!(damaged, OLD_FILE);
    fs::write(&path, damaged).expect("a file");

    let accounts = AccountRepository::new(&path).list().expect("loads");
    assert_eq!(names(&accounts), ["ops", "firm"]);
}

#[test]
fn many_accounts_with_the_same_words_still_differ() {
    let mut accounts: Vec<_> = (0..14)
        .map(|_| Account::from_address("", "mailbox@mailbox.example").expect("an account"))
        .collect();
    complete_stamps(&mut accounts);

    let mut unique = names(&accounts);
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 14);
    assert!(unique.iter().all(|name| (2..=6).contains(&name.len())));
    assert!(Stamp::new("a", StampColor::default()).is_err());
    assert!(Stamp::new("two w", StampColor::default()).is_err());
}

#[test]
fn accounts_stand_as_the_user_arranged_them() {
    let repository = AccountRepository::new(file("order.toml"));
    let [first, second, third] = ["a@example.com", "b@example.com", "c@example.com"]
        .map(|address| Account::from_address("Mira", address).expect("an account"));
    for account in [&first, &second, &third] {
        repository.save(account.clone()).expect("saved");
    }

    let order = [third.id.clone(), first.id.clone()];
    repository.arrange(&order).expect("arranged");

    let ids = |accounts: Vec<Account>| accounts.into_iter().map(|it| it.id).collect::<Vec<_>>();
    let expected = [third.id.clone(), first.id, second.id];
    assert_eq!(ids(repository.list().expect("loads")), expected);
    repository.save(third).expect("saved again");
    assert_eq!(ids(repository.list().expect("loads")), expected);
}

/// People edit the file by hand, and synchronising tools empty it.
#[test]
fn a_file_that_cannot_be_used_does_not_lose_the_accounts() {
    let path = file("rescued.toml");
    let copy = file("rescued.last.toml");
    let broken = file("rescued.broken.toml");
    let repository = AccountRepository::new(&path);
    fs::write(&path, "[[accounts]]\nid = ").expect("written");
    let error = repository.list_with_fault().expect_err("no copy yet");
    assert_eq!(error.line(), Some(2));
    fs::write(&path, OLD_FILE).expect("written");
    assert_eq!(repository.list().expect("read").len(), 2);

    for (damage, line) in [("", None), ("\n[[accounts", Some(2))] {
        fs::write(&path, damage).expect("written");
        let (accounts, fault) = repository.list_with_fault().expect("the copy");
        assert_eq!(accounts.len(), 2);
        assert_eq!(fault.expect("told").line(), line);
    }
    let first = repository.list().expect("read").remove(0);
    repository.remove(&first.id).expect("removed");

    assert_eq!(fs::read_to_string(&broken).expect("kept"), "\n[[accounts");
    let last = repository.list_with_fault().expect("read");
    assert!(last.1.is_none());
    repository.remove(&last.0[0].id).expect("removed");
    let (accounts, fault) = repository.list_with_fault().expect("read");
    assert!(accounts.is_empty() && fault.is_none(), "removed on purpose");
    fs::remove_file(copy).expect("the copy goes");
}
