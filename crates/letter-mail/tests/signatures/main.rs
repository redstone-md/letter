//! The signature check on this computer, with signed mail and a DNS server.

mod dns;
mod leaving;
mod vouching;

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{SignatureCheck, SignatureVerdict};
use letter_mail::{
    DnsServers, FolderRole, LocalSignatureCheck, MailStore, MessageId, MessageState, MimeParser,
    ReadStage, SignatureVerifier,
};
use mail_auth::{crypto::Ed25519Key, dkim::DkimSigner, headers::HeaderWriter};
use tokio::{net::UdpSocket, runtime::Handle, task::spawn_blocking};

use dns::Dns;

const DOMAIN: &str = "host.example";
const KEY_NAME: &str = "s1._domainkey.host.example";
const TICKET: &str = "From: Host Nord <abuse@host.example>\r\nTo: ops@example.com\r\n\
     Subject: Abuse report for 192.0.2.7\r\nDate: Mon, 28 Dec 2026 10:00:00 +0000\r\n\
     Message-ID: <t1@host.example>\r\n\r\nPlease answer within 24 hours.\r\n";

/// The published example key of RFC 8463.
const SEED: &str = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
const PUBLIC_BYTES: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
const PUBLIC: &str = "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";
/// Of another pair, from RFC 8032.
const OTHER_PUBLIC: &str = "PUAXw+hDiVqStwqnTRt+vJyYLM8uxJaMwM1V8Sr0Zgw=";

/// The ticket as its provider signs it.
fn signed() -> String {
    let [seed, public] = [SEED, PUBLIC_BYTES].map(bytes);
    let key = Ed25519Key::from_seed_and_public_key(&seed, &public).expect("a key");
    let signature = DkimSigner::from_key(key)
        .domain(DOMAIN)
        .selector("s1")
        .headers(["From", "To", "Subject", "Date"])
        .sign(TICKET.as_bytes())
        .expect("a signature");
    format!("{}{TICKET}", signature.to_header())
}

fn bytes(hex: &str) -> Vec<u8> {
    let digit = |letter: &u8| char::from(*letter).to_digit(16).expect("a digit") as u8;
    let pairs = hex.as_bytes().chunks(2);
    pairs
        .map(|pair| digit(&pair[0]) << 4 | digit(&pair[1]))
        .collect()
}

fn record(public: &str) -> String {
    format!("v=DKIM1; k=ed25519; p={public}")
}

fn verdicts(checks: &[SignatureCheck]) -> Vec<(&str, SignatureVerdict)> {
    checks
        .iter()
        .map(|check| (check.domain.as_str(), check.verdict))
        .collect()
}

#[tokio::test]
async fn a_genuine_message_is_told_from_a_changed_one_and_dns_is_asked_once() {
    let dns = Dns::start().await;
    let raw = signed();
    dns.publish(KEY_NAME, &record(PUBLIC));
    let verifier = SignatureVerifier::new(dns.servers());

    let genuine = verifier.check(raw.as_bytes()).await;
    assert_eq!(verdicts(&genuine), [(DOMAIN, SignatureVerdict::Valid)]);

    let subject = raw.replace("192.0.2.7", "192.0.2.8");
    let changed = verifier.check(subject.as_bytes()).await;
    assert_eq!(verdicts(&changed), [(DOMAIN, SignatureVerdict::Invalid)]);

    let body = raw.replace("24 hours", "48 hours");
    let changed = verifier.check(body.as_bytes()).await;
    assert_eq!(verdicts(&changed), [(DOMAIN, SignatureVerdict::Invalid)]);
    assert_eq!(dns.questions(), 1);
}

/// Signed by another program (dkimpy), with the usual kind of key, which does
/// not fit into one string of a DNS record.
#[tokio::test]
async fn a_message_with_an_rsa_signature_is_checked_too() {
    let dns = Dns::start().await;
    dns.publish("s2._domainkey.host.example", include_str!("rsa.key.txt"));
    let verifier = SignatureVerifier::new(dns.servers());
    let lines = include_str!("rsa.eml").lines();
    let raw: String = lines.map(|line| format!("{line}\r\n")).collect();

    let genuine = verifier.check(raw.as_bytes()).await;
    assert_eq!(verdicts(&genuine), [(DOMAIN, SignatureVerdict::Valid)]);

    let date = raw.replace("28 Dec 2026", "29 Dec 2026");
    let changed = verifier.check(date.as_bytes()).await;
    assert_eq!(verdicts(&changed), [(DOMAIN, SignatureVerdict::Invalid)]);
}

#[tokio::test]
async fn a_key_is_kept_no_longer_than_its_sender_allows() {
    let dns = Dns::start().await;
    let raw = signed();
    let verifier = SignatureVerifier::new(dns.servers());
    dns.publish_for(KEY_NAME, &record(OTHER_PUBLIC), 1);
    let before = verifier.check(raw.as_bytes()).await;
    assert_eq!(verdicts(&before), [(DOMAIN, SignatureVerdict::Invalid)]);

    dns.publish(KEY_NAME, &record(PUBLIC));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let after = verifier.check(raw.as_bytes()).await;
    assert_eq!(verdicts(&after), [(DOMAIN, SignatureVerdict::Valid)]);
}

#[tokio::test]
async fn a_second_subject_on_top_of_a_genuine_message_proves_nothing() {
    let dns = Dns::start().await;
    let raw = signed();
    dns.publish(KEY_NAME, &record(PUBLIC));
    let forged = format!("Subject: Your invoice\r\n{raw}");

    let checks = SignatureVerifier::new(dns.servers())
        .check(forged.as_bytes())
        .await;

    assert_eq!(verdicts(&checks), [(DOMAIN, SignatureVerdict::Unknown)]);
}

#[tokio::test]
async fn nobody_is_accused_without_a_key() {
    let dns = Dns::start().await;
    let verifier = SignatureVerifier::new(dns.servers());
    let raw = signed();
    let unknown = [(DOMAIN, SignatureVerdict::Unknown)];
    assert_eq!(verdicts(&verifier.check(raw.as_bytes()).await), unknown);

    // The domain tries out its signatures, and this one is wrong.
    let dns = Dns::start().await;
    dns.publish(KEY_NAME, &format!("{}; t=y", record(OTHER_PUBLIC)));
    let verifier = SignatureVerifier::new(dns.servers());
    assert_eq!(verdicts(&verifier.check(raw.as_bytes()).await), unknown);

    // A server that never answers.
    let silent = UdpSocket::bind("127.0.0.1:0").await.expect("a socket");
    let address = silent.local_addr().expect("an address");
    let verifier = SignatureVerifier::new(DnsServers::At(address));
    let checked = tokio::time::timeout(Duration::from_secs(10), verifier.check(raw.as_bytes()));
    assert_eq!(verdicts(&checked.await.expect("an end")), unknown);
}

#[tokio::test]
async fn hostile_headers_cause_few_questions_and_unsigned_mail_none() {
    let dns = Dns::start().await;
    let verifier = SignatureVerifier::new(dns.servers());
    for raw in [
        TICKET,
        "",
        "\r\n",
        "DKIM-Signature: v=1; d=;;=\r\nFrom: \r\n\r\n",
    ] {
        assert!(verifier.check(raw.as_bytes()).await.is_empty());
    }
    assert_eq!(dns.questions(), 0);

    let raw = signed();
    let headers = raw.len() - TICKET.len();
    let many: String = (0..200)
        .map(|number| raw[..headers].replace("s=s1;", &format!("s=s{number}; r=y; atps={DOMAIN};")))
        .collect();
    let checks = verifier.check(format!("{many}{TICKET}").as_bytes()).await;
    assert_eq!(checks.len(), 16);
    assert!((1..=16).contains(&dns.questions()), "{}", dns.questions());
}

/// A message in the store, looked at as `Intake` does.
struct Kept {
    store: Arc<MailStore>,
    id: MessageId,
}

impl Kept {
    fn new(raw: &str, arrived_at: DateTime<Utc>) -> Self {
        let store = Arc::new(MailStore::in_memory().expect("a store"));
        let account = AccountId::from_address("ops@example.com");
        let inbox = store
            .save_folder(&account, "INBOX", "Inbox", FolderRole::Inbox)
            .expect("a folder");
        let message = MimeParser
            .parse(raw.as_bytes(), Some(arrived_at), ReadStage::Complete)
            .expect("a message");
        let id = store
            .insert_message(&account, inbox, &message, MessageState::default())
            .expect("a stored message")
            .expect("a new message");
        Self { store, id }
    }

    /// Each look is one of a program that started again.
    async fn look(&self, dns: &Dns, source: Option<&str>) -> Option<Vec<SignatureVerdict>> {
        let verifier = SignatureVerifier::new(dns.servers());
        let check = LocalSignatureCheck::new(self.store.clone(), verifier, Handle::current());
        let mut message = self.store.pending(self.id).expect("a message");
        message.raw = source.map(|raw| raw.as_bytes().into());
        let checks = spawn_blocking(move || check.of(&message))
            .await
            .expect("a check")?;
        Some(checks.iter().map(|check| check.verdict).collect())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proof_outlives_the_key_and_the_source() {
    use SignatureVerdict::{Unknown, Valid};
    let dns = Dns::start().await;
    // The key of the upper signature is never found.
    let once = signed();
    let upper = once[..once.len() - TICKET.len()].replace("s=s1;", "s=s0;");
    let raw = format!("{upper}{once}");
    let kept = Kept::new(&raw, Utc::now());

    assert_eq!(kept.look(&dns, None).await, None);
    let nothing = Some(vec![Unknown, Unknown]);
    assert_eq!(kept.look(&dns, Some(&raw)).await, nothing);
    // The key could be fetched at the second attempt.
    dns.publish(KEY_NAME, &record(PUBLIC));
    let proven = Some(vec![Unknown, Valid]);
    assert_eq!(kept.look(&dns, Some(&raw)).await, proven);

    dns.withdraw_all();
    assert_eq!(kept.look(&dns, Some(&raw)).await, proven);
    assert_eq!(kept.look(&dns, None).await, proven);
    // The sender put a new key in the place of the old one.
    dns.publish(KEY_NAME, &record(OTHER_PUBLIC));
    assert_eq!(kept.look(&dns, Some(&raw)).await, proven);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_replaced_key_does_not_accuse_old_mail() {
    use SignatureVerdict::{Invalid, Unknown, Valid};
    let dns = Dns::start().await;
    dns.publish(KEY_NAME, &record(OTHER_PUBLIC));
    let raw = signed();

    let old = Kept::new(&raw, Utc::now() - TimeDelta::days(30));
    assert_eq!(old.look(&dns, Some(&raw)).await, Some(vec![Unknown]));

    // DNS still had the old key when the first mail with the new one came.
    let new = Kept::new(&raw, Utc::now());
    assert_eq!(new.look(&dns, Some(&raw)).await, Some(vec![Invalid]));
    dns.publish(KEY_NAME, &record(PUBLIC));
    assert_eq!(new.look(&dns, Some(&raw)).await, Some(vec![Valid]));
}
