//! Who wrote, on the line below the cases.

use super::*;
use crate::session::attention::BoardReader;

const LEO: &str = "Leo Marsh <leo@marsh.example>";

impl Bench {
    /// The user wrote to somebody before.
    fn sent_to(&self, to: &str) {
        let at = Utc::now() - TimeDelta::days(5);
        let raw = format!(
            "From: {ME}\r\nTo: {to}\r\nDate: {}\r\nMessage-ID: <s1@me.example>\r\n\
             Subject: Hello\r\n\r\nSee you on Saturday.\r\n",
            at.to_rfc2822(),
        );
        let message = MimeParser.parse(raw.as_bytes(), Some(at), ReadStage::Complete);
        let account = AccountId::from_address(ME);
        let sent = self.store.folder_with_role(&account, FolderRole::Sent);
        let (sent, message) = (sent.expect("a folder").id, message.expect("a mail"));
        let state = MessageState {
            uid: Some(1),
            ..MessageState::default()
        };
        let stored = self.store.insert_message(&account, sent, &message, state);
        stored.expect("stored").expect("a new mail");
    }
}

#[test]
fn a_person_stands_once_with_the_number_of_their_mails() {
    let bench = Bench::new();
    let desk = bench.start();
    bench.sent_to(LEO);
    bench.receive(
        LEO,
        "Saturday",
        "I will bring the book.",
        TimeDelta::hours(3),
    );
    let newest = bench.receive(
        LEO,
        "The day after",
        "I will bring the photos of the summer as well.",
        TimeDelta::hours(1),
    );
    desk.catch_up().expect("caught up");

    let reader = BoardReader::new(bench.store.clone(), bench.work.clone());
    let people = reader.read(Utc::now()).expect("a board").people.new;
    let rows: Vec<_> = people
        .iter()
        .map(|row| (row.who.as_str(), row.mails, row.id))
        .collect();
    assert_eq!(rows, [("Leo Marsh", 2, newest)]);
}
