//! Honest mail from servers that are set up in all kinds of ways.

use letter_attention::{Proof, Standing};
use letter_core::{SignatureCheck, SignatureVerdict, TraceLine};

use crate::world::{OWN, OWN_MX, World, at_gmail, mail, received, results};

const HOST: &str = "Host Nord <abuse@tickets.host.example>";

#[test]
fn dkim_or_spf_of_the_visible_owner_is_enough() {
    let genuine = [
        "dkim=pass header.i=@host.example header.s=s1 header.b=abc; dmarc=pass (p=NONE) header.from=host.example",
        "dkim=pass header.d=mailer.example; dkim=pass header.d=host.example",
        "dkim=fail (2048-bit key; unprotected) header.d=host.example; dkim=pass header.d=host.example",
        "dkim=temperror header.d=host.example; spf=pass (google.com: domain of b@host.example designates 192.0.2.9) smtp.mailfrom=b@host.example",
        "DKIM/1 = pass header.d = \"Host.Example\"",
        // The greeting is checked apart from the envelope sender.
        "spf=none smtp.helo=mail.host.example; spf=pass smtp.mailfrom=b@host.example",
        "dkim=pass header.b=AbCdEf== header.d=host.example",
        "spf=pass smtp.mailfrom=<bounce+me=example.org@mail.host.example>",
    ];
    for found in genuine {
        let facts = World::new().check(&at_gmail(HOST, found));
        assert_eq!(
            (facts.standing, facts.proof),
            (Standing::Proven, Proof::ServerResults),
            "{found}"
        );
    }
}

#[test]
fn icloud_writes_one_header_for_each_method_and_spf_apart() {
    let trace = |dkim: &str, last: TraceLine| {
        vec![
            received(
                "p11-mailgateway-smtp-3",
                "p00-icloudmta-smtpin-1",
                "192.0.2.5",
            ),
            received("p00-icloudmta-smtpin-1", "mail.host.example", "192.0.2.9"),
            results("bimi.icloud.com; bimi=skipped"),
            results(&format!("dkim-verifier.icloud.com; {dkim}")),
            last,
        ]
    };
    let spf = "pass (spf.icloud.com: domain of bounce@host.example designates 192.0.2.9 as permitted \
               sender) receiver=spf.icloud.com; client-ip=192.0.2.9; envelope-from=bounce@host.example";
    let signed = "dkim-verifier.icloud.com; dkim=pass (1024-bit key) header.d=host.example";
    for (dkim, last) in [
        ("dkim=none", TraceLine::Spf(spf.into())),
        ("dkim=fail header.d=mailer.example", results(signed)),
    ] {
        let facts = World::new().check(&mail(HOST, "p42-imap.mail.me.com", trace(dkim, last)));
        assert_eq!(facts.standing, Standing::Proven);
    }
}

/// Postfix hands the mail to Dovecot, and a filter passes it on once more.
#[test]
fn a_learnt_server_may_write_above_or_below_its_own_line() {
    let handed_on = || {
        vec![
            received(OWN_MX, OWN_MX, ""),
            received(OWN_MX, "localhost", "127.0.0.1"),
        ]
    };
    let border = || received(OWN_MX, "mail.host.example", "192.0.2.9");
    let found = || results("mx.example.org; dkim=pass header.d=host.example");
    let spf = || {
        TraceLine::Spf("Pass (mailfrom) identity=mailfrom; envelope-from=\"b@host.example\"; receiver=<UNKNOWN>".into())
    };
    for lines in [
        vec![border(), found()],
        vec![found(), border()],
        vec![spf(), border()],
    ] {
        let mut trace = handed_on();
        trace.extend(lines);
        let mut evidence = mail(HOST, OWN, trace);
        evidence.receiver.result_servers = vec![OWN_MX.into()];
        assert_eq!(World::new().check(&evidence).standing, Standing::Proven);
    }

    let unlearnt = mail(HOST, OWN, vec![border(), found()]);
    assert_eq!(
        World::new().check(&unlearnt).standing,
        Standing::NotConfirmed
    );
}

#[test]
fn missing_results_are_not_confirmed_even_after_proven_mail() {
    let world = World::new();
    let proven = at_gmail(HOST, "dkim=pass header.d=host.example");
    world.receive(&proven, &[10, 20, 40]);
    let signed_but_unchecked = {
        let mut evidence = at_gmail(HOST, "spf=pass smtp.mailfrom=mailer.example");
        let signature = TraceLine::Dkim("v=1; a=rsa-sha256; d=host.example; s=s1".into());
        evidence.content.trace.push(signature);
        evidence
    };
    let silent = [
        mail(
            HOST,
            OWN,
            vec![received(OWN_MX, "mail.host.example", "192.0.2.9")],
        ),
        mail(HOST, OWN, Vec::new()),
        at_gmail(
            HOST,
            "dkim=temperror header.d=host.example; spf=none smtp.mailfrom=mailer.example",
        ),
        signed_but_unchecked,
    ];
    for evidence in silent {
        let facts = world.check(&evidence);
        assert_eq!(facts.standing, Standing::NotConfirmed);
        assert!(facts.relation.is_known());
    }
}

/// The ticket system of a provider that signs everything else.
#[test]
fn an_address_that_never_signs_contradicts_nothing() {
    let world = World::new();
    world.receive(
        &at_gmail("news@host.example", "dkim=pass header.d=host.example"),
        &[1, 2, 3, 4, 5, 6, 7, 8],
    );
    let ticket = at_gmail(
        "tickets@host.example",
        "spf=softfail smtp.mailfrom=host.example",
    );
    assert_eq!(world.check(&ticket).standing, Standing::Contradicted);
    world.receive(&ticket, &[10, 20, 30]);

    assert_eq!(world.check(&ticket).standing, Standing::NotConfirmed);
}

/// A real ticket may fail DMARC. "Earlier mail was confirmed" would be untrue,
/// and a contradiction gets no alert of its own.
#[test]
fn a_failed_policy_does_not_accuse_a_sender_who_always_fails_it() {
    let world = World::new();
    let ticket = at_gmail(
        "tickets@host.example",
        "dkim=none; spf=pass smtp.mailfrom=helpdesk.example; dmarc=fail (p=NONE) header.from=host.example",
    );
    assert_eq!(world.check(&ticket).standing, Standing::Contradicted);
    world.receive(&ticket, &[10, 20, 30]);
    assert_eq!(world.check(&ticket).standing, Standing::NotConfirmed);

    // Signed by the owner, whose policy asks for the exact name.
    let strict = "dkim=pass header.d=host.example; dmarc=fail header.from=tickets.host.example";
    let facts = World::new().check(&at_gmail(HOST, strict));
    assert_eq!(facts.standing, Standing::NotConfirmed);
}

#[test]
fn a_signature_checked_here_proves_and_an_unknown_one_does_not_accuse() {
    let judged = |verdict| {
        let mut evidence = mail(HOST, OWN, vec![received(OWN_MX, "a.example", "192.0.2.9")]);
        evidence.signatures = Some(vec![SignatureCheck {
            domain: "host.example".into(),
            verdict,
        }]);
        let world = World::new();
        world.receive(&at_gmail(HOST, "dkim=pass header.d=host.example"), &[1, 9]);
        let facts = world.check(&evidence);
        (facts.standing, facts.proof)
    };

    assert_eq!(
        judged(SignatureVerdict::Valid),
        (Standing::Proven, Proof::LocalSignature)
    );
    assert_eq!(
        judged(SignatureVerdict::Unknown),
        (Standing::NotConfirmed, Proof::None)
    );
    assert_eq!(judged(SignatureVerdict::Invalid).0, Standing::Contradicted);
}
