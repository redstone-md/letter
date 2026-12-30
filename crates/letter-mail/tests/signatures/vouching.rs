//! Whether a one-click request may go out for a mail.

use letter_mail::{DnsServers, SignatureVerifier, Voucher};
use mail_auth::{crypto::Ed25519Key, dkim::DkimSigner, headers::HeaderWriter};
use tokio::net::UdpSocket;

use super::{KEY_NAME, OTHER_PUBLIC, PUBLIC, PUBLIC_BYTES, SEED, bytes, dns::Dns, record};

pub const BOTH: [&str; 4] = [
    "From",
    "Subject",
    "List-Unsubscribe",
    "List-Unsubscribe-Post",
];

pub fn newsletter(from: &str) -> String {
    format!(
        "From: News <{from}>\r\nTo: ops@example.com\r\nSubject: Sale\r\n\
         List-Unsubscribe: <https://host.example/u/1>\r\n\
         List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nHello\r\n"
    )
}

/// Signed by `host.example`.
pub fn signed(raw: &str, headers: &[&str]) -> String {
    let [seed, public] = [SEED, PUBLIC_BYTES].map(bytes);
    let key = Ed25519Key::from_seed_and_public_key(&seed, &public).expect("a key");
    let signature = DkimSigner::from_key(key)
        .domain("host.example")
        .selector("s1")
        .headers(headers.iter().copied())
        .sign(raw.as_bytes())
        .expect("a signature");
    format!("{}{raw}", signature.to_header())
}

#[tokio::test]
async fn only_a_signature_of_the_sender_over_both_headers_vouches() {
    let dns = Dns::start().await;
    dns.publish(KEY_NAME, &record(PUBLIC));
    let verifier = SignatureVerifier::new(dns.servers());
    let vouch = async |raw: &str| verifier.vouch(raw.as_bytes()).await.request;
    let own = newsletter("news@host.example");
    let genuine = signed(&own, &BOTH);

    assert_eq!(vouch(&genuine).await, Voucher::Signed);
    let below = newsletter("news@mail.host.example");
    assert_eq!(vouch(&signed(&below, &BOTH)).await, Voucher::Signed);

    let stranger = newsletter("news@bank.example");
    let two = own.replace(
        "<news@host.example>",
        "<news@host.example>, <a@bank.example>",
    );
    let second = "List-Unsubscribe: <https://other.example/u>\r\n";
    for (raw, why) in [
        (own.clone(), "unsigned"),
        (signed(&own, &BOTH[..3]), "without the second header"),
        (signed(&own, &["From", "Subject"]), "without both"),
        (signed(&stranger, &BOTH), "of a stranger"),
        (signed(&two, &BOTH), "for two senders"),
        (genuine.replace("u/1", "u/2"), "changed"),
        (format!("{second}{genuine}"), "with a second address"),
    ] {
        assert_eq!(vouch(&raw).await, Voucher::Missing, "{why}");
    }
}

#[tokio::test]
async fn a_key_that_is_away_wrong_or_on_trial_does_not_vouch() {
    let raw = signed(&newsletter("news@host.example"), &BOTH);
    let trial = format!("{}; t=y", record(PUBLIC));
    let wrong = record(OTHER_PUBLIC);
    // A key that was taken away is an answer.
    for key in [None, Some(trial), Some(wrong)] {
        let dns = Dns::start().await;
        if let Some(key) = &key {
            dns.publish(KEY_NAME, key);
        }
        let verifier = SignatureVerifier::new(dns.servers());
        let vouched = verifier.vouch(raw.as_bytes()).await.request;
        assert_eq!(vouched, Voucher::Missing, "{key:?}");
    }

    let silent = UdpSocket::bind("127.0.0.1:0").await.expect("a socket");
    let address = silent.local_addr().expect("an address");
    let verifier = SignatureVerifier::new(DnsServers::At(address));
    let vouched = verifier.vouch(raw.as_bytes()).await.request;
    assert_eq!(vouched, Voucher::NoAnswer);
}
