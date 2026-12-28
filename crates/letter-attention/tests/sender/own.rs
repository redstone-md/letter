//! The user's own servers and forwarders.

use letter_attention::{Evidence, ObjectKind, OwnObject, Proof, Standing};
use letter_core::{Address, AddressPattern};

use crate::{
    ledger::Book,
    world::{OWN, OWN_MX, World, at_gmail, mail, received},
};

fn world() -> World {
    let object = |kind, value: &str| OwnObject {
        kind,
        value: value.into(),
    };
    World::with(Book {
        objects: vec![
            object(ObjectKind::Address, "192.0.2.14"),
            object(ObjectKind::Host, "web-1"),
        ],
        ..Book::default()
    })
}

fn from_web_1(sender: &str) -> Evidence {
    mail(
        sender,
        OWN,
        vec![
            received(OWN_MX, "web-1.example.org", "192.0.2.14"),
            received("web-1.example.org", "", ""),
        ],
    )
}

#[test]
fn the_last_hop_proves_mail_of_an_own_host() {
    for sender in [
        "root@web-1",
        "Cron <root@web-1.example.org>",
        "root@localhost",
    ] {
        let facts = world().check(&from_web_1(sender));
        assert_eq!(
            (facts.standing, facts.proof),
            (Standing::Proven, Proof::OwnHost),
            "{sender}"
        );
        assert_eq!(
            World::new().check(&from_web_1(sender)).standing,
            Standing::NotConfirmed
        );
    }
    let on_the_server_itself = mail(
        "root@example.org",
        OWN,
        vec![received("web-1.example.org", "", "")],
    );
    assert_eq!(world().check(&on_the_server_itself).proof, Proof::OwnHost);
}

#[test]
fn an_own_host_does_not_vouch_for_strangers() {
    let bank = from_web_1("Bank <info@bank.example>");
    assert_eq!(
        world().check(&bank).standing,
        Standing::NotConfirmed,
        "a hacked web server"
    );

    let named = mail(
        "root@web-1",
        OWN,
        vec![received(OWN_MX, "web-1.example.org", "192.0.2.66")],
    );
    assert_eq!(
        world().check(&named).standing,
        Standing::NotConfirmed,
        "only the name"
    );

    let mut relayed = from_web_1("root@web-1.example.org");
    relayed.content.trace[1] = received("web-1.example.org", "vps.example", "192.0.2.66");
    assert_eq!(
        world().check(&relayed).standing,
        Standing::NotConfirmed,
        "passed on"
    );
}

#[test]
fn forwarding_breaks_checks_without_contradicting_the_sender() {
    let failed = "dkim=fail header.d=host.example; spf=softfail smtp.mailfrom=b@host.example; \
                  dmarc=fail header.from=host.example";
    let forwarded = |from: &str, delivered_to: &[&str], to: &str| {
        let mut evidence = at_gmail(from, failed);
        evidence.receiver.own_addresses = vec![AddressPattern::Exact("me@gmail.com".into())];
        evidence.receiver.forwarders = vec!["me@uni.example".into()];
        evidence.content.delivered_to = delivered_to.iter().map(|&to| to.into()).collect();
        evidence.content.to = vec![Address::new("", to)];
        let facts = World::new().check(&evidence);
        (facts.is_forwarded_by_me, facts.standing)
    };
    let from = "abuse@host.example";

    let by_header = forwarded(
        from,
        &["me@gmail.com", "me@uni.example"],
        "team@uni.example",
    );
    assert_eq!(by_header, (true, Standing::NotConfirmed));
    // To is chosen by the sender, and nothing shows the way over the forwarder.
    let claimed = forwarded(from, &["me@gmail.com"], "me@uni.example");
    assert_eq!(claimed, (false, Standing::Contradicted));
}
