//! Known or new, as of the arrival of a message.

use letter_attention::{Evidence, OrganisationId, Party, Relation, Standing};
use letter_core::Address;

use crate::{
    ledger::{Book, organisation},
    world::{OWN, OWN_MX, World, at_gmail, mail, received},
};

const PROVEN: &str = "dkim=pass header.d=host.example";

fn genuine() -> Evidence {
    at_gmail("abuse@host.example", PROVEN)
}

fn host() -> Party {
    Party::Organisation(OrganisationId::new("host.example"))
}

#[test]
fn three_proven_mails_over_14_days_make_an_organisation_known() {
    let cases: [(&[i64], Relation); 4] = [
        (&[], Relation::New),
        (&[80, 81, 82], Relation::New),
        (&[80, 85, 94], Relation::KnownOrganisation),
        // Read later, but it arrived after the message in question.
        (&[80, 85, 101], Relation::New),
    ];
    for (days, expected) in cases {
        let world = World::new();
        world.receive(&genuine(), days);
        assert_eq!(world.check(&genuine()).relation, expected, "{days:?}");
    }
    let forger = World::new();
    forger.receive(
        &at_gmail("abuse@host.example", "dkim=none"),
        &[10, 20, 40, 60],
    );
    assert_eq!(forger.check(&genuine()).relation, Relation::New);
}

#[test]
fn while_little_mail_was_read_one_proven_mail_is_enough() {
    let world = World::just_started();
    assert_eq!(world.check(&genuine()).relation, Relation::New);
    world.receive(&genuine(), &[99]);
    assert_eq!(
        world.check(&genuine()).relation,
        Relation::KnownOrganisation
    );
}

#[test]
fn writing_to_somebody_makes_a_person_and_the_organisation_known() {
    let world = World::new();
    world.wrote_to(host(), "anna@host.example", 10);
    let relation = |from| world.check(&at_gmail(from, PROVEN)).relation;

    assert_eq!(
        relation("anna@host.example"),
        Relation::KnownPerson { times_written: 1 }
    );
    assert_eq!(
        relation("petr@mail.host.example"),
        Relation::KnownOrganisation
    );
}

#[test]
fn at_a_public_provider_only_the_address_counts() {
    let world = World::new();
    let person =
        |name: &str| at_gmail(&format!("{name}@gmail.com"), "dkim=pass header.d=gmail.com");
    world.receive(&person("anna"), &[10, 20, 40]);
    world.wrote_to(Party::Person("petr@gmail.com".into()), "petr@gmail.com", 10);

    let anna = world.check(&person("anna"));
    assert_eq!(anna.party, Party::Person("anna@gmail.com".into()));
    assert_eq!(anna.relation, Relation::New);
    assert!(world.check(&person("petr")).relation.is_known());
}

#[test]
fn joined_domains_are_one_organisation_and_an_important_one_is_known() {
    let domains = ["host.example", "abuse-desk.example"];
    let world = World::with(Book {
        organisations: vec![organisation(&domains, true)],
        ..Book::default()
    });
    let mut ticket = at_gmail(
        "a@abuse-desk.example",
        "dkim=pass header.d=abuse-desk.example",
    );
    ticket.content.reply_to = vec![Address::new("", "answers@mail.host.example")];

    let facts = world.check(&ticket);

    assert_eq!(
        (facts.party, facts.relation),
        (host(), Relation::KnownOrganisation)
    );
    assert!(!facts.answers_go_elsewhere);
    // One domain does not sign for the other.
    let crossed = at_gmail("a@abuse-desk.example", PROVEN);
    assert_eq!(world.check(&crossed).standing, Standing::NotConfirmed);
    ticket
        .content
        .reply_to
        .push(Address::new("Host Nord", "host.nord@gmail.com"));
    assert!(world.check(&ticket).answers_go_elsewhere);
}

/// A university that checks nothing: the same way as before has to do.
#[test]
fn without_results_the_network_of_the_last_hop_makes_a_relation() {
    let arrived = |from_name: &str, address: &str| {
        let mut evidence = mail(
            "abuse@host.example",
            OWN,
            vec![
                received("store.example.org", "mx.example.org", "10.0.0.5"),
                received(OWN_MX, from_name, address),
                // What a forger would bring along.
                received("mail.host.example", "a", "192.0.2.9"),
            ],
        );
        evidence.receiver.has_no_results = true;
        evidence
    };
    let world = World::new();
    world.receive(&arrived("mail.host.example", "192.0.2.9"), &[10, 20, 40]);
    let relation = |evidence: &Evidence| world.check(evidence).relation;

    assert_eq!(
        relation(&arrived("mail2.host.example", "192.0.2.77")),
        Relation::KnownOrganisation
    );
    assert_eq!(
        relation(&arrived("mail.host.example", "2001:db8::9")),
        Relation::New
    );
    let mut checked = arrived("mail.host.example", "192.0.2.9");
    checked.receiver.has_no_results = false;
    assert_eq!(relation(&checked), Relation::New);

    // Every mail comes through the own relay, so it says nothing.
    let relayed = || {
        let mut evidence = arrived("", "");
        evidence.content.trace = vec![received("store.example.org", OWN_MX, "192.0.2.25")];
        evidence
    };
    let world = World::new();
    world.receive(&relayed(), &[10, 20, 40]);
    assert_eq!(world.check(&relayed()).relation, Relation::New);
}
