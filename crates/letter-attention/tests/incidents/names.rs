//! What a notice is about: the name that its end has to repeat.

use letter_attention::ServiceState::{Normal, Trouble};

use crate::world::{Desk, Notice};

/// Where only the label tells the state, the whole title is the name: the end
/// of one alert must not end another one of the same server.
#[test]
fn a_label_pairs_whole_titles() {
    let desk = Desk::new();
    let read = |subject: &str| {
        let read = desk.state(&Notice::new(0, subject, "Labels: severity = page"));
        let read = read.unwrap_or_else(|| panic!("nothing in {subject:?}"));
        (read.state, (read.topic, read.object))
    };
    let start = read("[FIRING:1] High latency on web-1 (shop)");
    let end = read("[RESOLVED:2] High latency on web-1 (shop)");
    let other = read("[RESOLVED] High load on web-1 (shop)");
    assert_eq!((start.0, end.0, other.0), (Trouble, Normal, Normal));
    assert_eq!(start.1, end.1);
    assert_ne!(start.1, other.1);
}

#[test]
fn the_addresses_of_attackers_are_not_the_target() {
    let desk = Desk::new();
    let text =
        "Attack detected. Sources: 203.0.113.7, 203.0.113.8, 203.0.113.9. Target: 192.0.2.14.";
    let read = desk.state(&Notice::new(
        0,
        "DDoS attack against 192.0.2.14 (AS64500)",
        text,
    ));
    assert_eq!(read.expect("a state").object, "192.0.2.14");
    let read = desk.state(&Notice::new(0, "Security notice", text));
    assert_eq!(read.expect("a state").object, "192.0.2.14");
}

/// Two checks of one server are two streams.
#[test]
fn the_name_holds_what_is_checked() {
    let desk = Desk::new();
    let object = |subject: &str| {
        let read = desk.state(&Notice::new(0, subject, ""));
        read.unwrap_or_else(|| panic!("nothing in {subject:?}"))
            .object
    };
    assert_ne!(
        object("HTTP on web-1 is down"),
        object("SSH on web-1 is up")
    );
    assert_ne!(
        object("Backup of web-1 failed: photos"),
        object("Backup of web-1 completed successfully: mail")
    );
    assert_eq!(
        object("Attack detected on web-1 (192.0.2.14)"),
        object("The attack on 192.0.2.14, web-1, has ended")
    );
}
