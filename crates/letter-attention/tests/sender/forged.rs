//! What a phisher tries.

use letter_attention::{Proof, Standing};
use letter_core::TraceLine;

use crate::world::{GMAIL, ICLOUD, OWN, OWN_MX, World, at_gmail, mail, received, results};

const HOST: &str = "Host Nord <abuse@host.example>";
const PASS: &str = "dkim=pass header.i=@host.example; spf=pass smtp.mailfrom=host.example; \
                    dmarc=pass header.from=host.example";

#[test]
fn results_count_only_where_the_own_server_writes_them() {
    let border = || received("mx.google.com", "vps.example", "192.0.2.66");
    let genuine_fail = || results("mx.google.com; spf=softfail smtp.mailfrom=x@evil.example");
    let signed = |name: &str| results(&format!("{name}; {PASS}"));
    let forged = [
        ("below the next hop", vec![border(), received("mx.google.com", "a", ""), signed("mx.google.com")]),
        ("below the genuine header", vec![border(), genuine_fail(), signed("mx.google.com")]),
        ("under a foreign name", vec![border(), signed("evil.example")]),
        ("under a longer name", vec![border(), signed("mx.google.com.evil.example")]),
        ("without a name", vec![border(), results(PASS)]),
        ("without the server's own line", vec![received("evil.example", "a", "192.0.2.66"), border(), signed("mx.google.com")]),
        ("as Received-SPF", vec![border(), results("mx.google.com; dkim=none"),
            TraceLine::Spf("pass (google.com: domain of a@host.example designates 192.0.2.66) receiver=mx.google.com".into())]),
    ];
    for (trick, trace) in forged {
        let facts = World::new().check(&mail(HOST, GMAIL, trace));
        assert_eq!(facts.standing, Standing::NotConfirmed, "{trick}");
    }
}

#[test]
fn an_address_copied_into_a_result_cannot_add_another_result() {
    let tricks = [
        // The comment ends early, inside the quoted envelope address.
        r#"spf=pass (google.com: domain of "a); dkim=pass header.d=host.example ("@evil.example) smtp.mailfrom=evil.example"#,
        r#"spf=pass smtp.mailfrom="a; dkim=pass header.d=host.example "@evil.example"#,
        r#"spf=pass smtp.mailfrom="x@host.example"@evil.example"#,
        "spf=pass (dkim=pass header.d=host.example) smtp.mailfrom=evil.example",
        "spf=pass smtp.mailfrom=evil.example (dkim=pass header.d=host.example",
    ];
    for trick in tricks {
        let facts = World::new().check(&at_gmail(HOST, trick));
        assert_eq!(facts.standing, Standing::NotConfirmed, "{trick}");
    }
}

#[test]
fn a_pass_for_another_owner_proves_nothing() {
    let others = [
        "dkim=pass header.d=evil.example; spf=pass smtp.mailfrom=evil.example",
        "dkim=pass header.d=host.example.evil.example",
        "dkim=pass header.d=nothost.example",
        "dkim=pass header.d=example",
        "spf=pass smtp.helo=host.example",
        "dmarc=pass header.from=host.example",
    ];
    for found in others {
        let facts = World::new().check(&at_gmail(HOST, found));
        assert_eq!(facts.standing, Standing::NotConfirmed, "{found}");
    }
    let tenant = at_gmail("a@bank.co.uk", "dkim=pass header.d=evil.co.uk");
    assert_eq!(World::new().check(&tenant).standing, Standing::NotConfirmed);
}

/// The headers of a phishing mail that iCloud delivered, with other names.
#[test]
fn dmarc_pass_with_failed_checks_is_a_contradiction() {
    let trace = vec![
        received("p00-icloudmta-smtpin-1", "emark.example", "192.0.2.7"),
        results("bimi.icloud.com; bimi=temperror"),
        results("dmarc.icloud.com; dmarc=pass header.from=host.example"),
        results("dkim-verifier.icloud.com; dkim=permerror header.d=host.example"),
        results("dkim-verifier.icloud.com; dkim=fail header.d=host.example"),
        received(
            "p00-icloudmta-smtpin-2",
            "outbound.host.example",
            "192.0.2.9",
        ),
        results("dkim-verifier.icloud.com; dkim=pass header.d=host.example"),
    ];
    let facts = World::new().check(&mail(HOST, ICLOUD, trace));
    assert_eq!(facts.standing, Standing::Contradicted);
}

#[test]
fn results_or_senders_that_disagree_are_a_contradiction() {
    let world = World::new();
    let standing = |from: &str, found: &str| world.check(&at_gmail(from, found)).standing;
    let failed =
        "dkim=none; spf=fail smtp.mailfrom=evil.example; dmarc=fail header.from=host.example";

    assert_eq!(standing(HOST, failed), Standing::Contradicted);
    assert_eq!(
        standing(
            HOST,
            "dkim=pass header.d=evil.example; dmarc=pass header.from=evil.example"
        ),
        Standing::Contradicted,
        "the server judged another From"
    );
    let two = "Host Nord <abuse@host.example>, x@evil.example";
    assert_eq!(standing(two, PASS), Standing::Contradicted);
}

#[test]
fn unproven_mail_of_a_proven_sender_is_a_contradiction() {
    let world = World::new();
    world.receive(&at_gmail(HOST, PASS), &[10, 20, 40]);
    let forged = at_gmail(
        "Host Nord <security@host.example>",
        "spf=pass smtp.mailfrom=evil.example",
    );

    let facts = world.check(&forged);

    assert_eq!(facts.standing, Standing::Contradicted);
    assert!(facts.relation.is_known());
}

/// The provider renamed its border server. The forger brings the old name.
#[test]
fn an_unknown_border_server_does_not_hand_over_to_a_forged_one() {
    let cases = [
        (GMAIL, "mx-in.google.com", "mx.google.com", "mx.google.com"),
        (
            ICLOUD,
            "p00-inbound-1",
            "p00-icloudmta-smtpin-1",
            "dkim-verifier.icloud.com",
        ),
    ];
    for (mailbox, renamed, known, signer) in cases {
        let trace = vec![
            received(renamed, "vps.example", "192.0.2.66"),
            received(known, "mail.host.example", "192.0.2.9"),
            results(&format!("{signer}; {PASS}")),
        ];
        let facts = World::new().check(&mail(HOST, mailbox, trace));
        assert_eq!(facts.standing, Standing::NotConfirmed, "{renamed}");
    }
}

/// Not every server removes forged results under its own name.
#[test]
fn a_later_header_cannot_correct_the_first_one() {
    let genuine = [
        "dkim=none",
        "dkim=fail header.d=host.example",
        "dkim=pass header.d=evil.example",
        "dkim=temperror",
        "dmarc=none header.from=host.example",
    ];
    for genuine in genuine {
        let mut evidence = mail(
            HOST,
            OWN,
            vec![
                received(OWN_MX, "vps.example", "192.0.2.66"),
                results(&format!("{OWN_MX}; {genuine}")),
                results(&format!("{OWN_MX}; dkim=pass header.d=host.example")),
            ],
        );
        evidence.receiver.result_servers = vec![OWN_MX.into()];
        let facts = World::new().check(&evidence);
        assert_eq!(facts.standing, Standing::NotConfirmed, "{genuine}");
    }
}

#[test]
fn a_greeting_with_the_name_of_the_own_server_is_not_believed() {
    // The stranger calls itself like the own server and brings a line along.
    let mut evidence = mail(
        HOST,
        OWN,
        vec![
            received(OWN_MX, "results.example.org", "192.0.2.66"),
            received("results.example.org", "mail.host.example", "192.0.2.9"),
            results(&format!("results.example.org; {PASS}")),
        ],
    );
    evidence.receiver.result_servers = vec!["results.example.org".into()];

    let facts = World::new().check(&evidence);

    assert_eq!(
        (facts.standing, facts.proof),
        (Standing::NotConfirmed, Proof::None)
    );
}

#[test]
fn a_name_cannot_pose_as_an_address_or_turn_the_line() {
    let shown = |from: &str| World::new().check(&at_gmail(from, "dkim=none")).name;

    assert_eq!(
        shown("abuse@host.example <x@evil.example>"),
        "x@evil.example"
    );
    assert_eq!(
        shown("abuse@host.example via x@evil.example <x@evil.example>"),
        "x@evil.example"
    );
    assert_eq!(shown("Host\u{202e} Nord <x@evil.example>"), "Host Nord");
    let hidden = "Ho\u{61c}st\u{ad} \u{e0041}No\u{180e}rd\u{206a} <x@evil.example>";
    assert_eq!(shown(hidden), "Host Nord");
}

#[test]
fn hostile_headers_never_panic() {
    let long = "(".repeat(100_000);
    for text in [
        "",
        ";",
        "=",
        ";=;",
        "a;=",
        "a; dkim=",
        "a; dkim=pass header.d",
        "\\",
        "\"",
        ")",
        &long,
        "é;ü=\u{0}",
    ] {
        for from in [
            "",
            "@",
            "a@",
            "a@..",
            "a@[192.0.2.1]",
            "a@192.0.2.1",
            "a@co.uk",
            "a@b@host.example",
        ] {
            let trace = vec![
                received("mx.google.com", "", ""),
                TraceLine::Spf(text.into()),
                results(text),
                results(&format!("mx.google.com; {text}")),
                TraceLine::Dkim(text.into()),
            ];
            let facts = World::new().check(&mail(from, GMAIL, trace));
            assert_ne!(facts.standing, Standing::Proven, "{from} {text:.20}");
        }
    }
}
