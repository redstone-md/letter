//! Letters for later, newsletters and saved replies on another computer.

use letter_core::BulkMarks;
use letter_mail::{
    AttachedFile, Draft, DraftStore, Filing, NewUnsubscribe, Newsletter, OutboxLog, SendPlan,
    SendResult, ServerCopy, UnsubscribeLog, UnsubscribeResult, UnsubscribeState,
};
use letter_settings::{SavedReply, Settings};

use crate::{
    computer::{ALL, Computer, now},
    mail::{hour, key},
    together::outgoing,
};

pub fn wish(name: &str) -> NewUnsubscribe {
    NewUnsubscribe {
        newsletter: Newsletter {
            account: key(1).account().clone(),
            name: name.into(),
        },
        sender: "news@shop.example".into(),
        message: key(1),
        marks: BulkMarks {
            unsubscribe: Some("<mailto:leave@shop.example>".into()),
            ..BulkMarks::default()
        },
        send_after: hour(2),
    }
}

impl Computer {
    /// Leaves a newsletter by a letter that waits in the outbox.
    fn write_to_list(&self, name: &str) {
        let id = self.work.wish(hour(1), &wish(name)).expect("a wish");
        let letter = outgoing(&format!("{name}@example.com"), hour(2));
        let letter = OutboxLog::add(&self.work, hour(2), &letter).expect("a letter");
        self.work
            .end(id, hour(2), &UnsubscribeResult::Written(letter.0))
            .expect("written");
    }

    fn sent(&self, name: &str) {
        let rfc_id = format!("{name}@example.com");
        self.work
            .finish(&rfc_id, hour(3), &SendResult::Accepted, hour(3))
            .expect("sent");
    }

    fn wish(&self, name: &str) -> (UnsubscribeState, Option<UnsubscribeResult>) {
        let wish = self.work.wish_about(&wish(name).newsletter).expect("read");
        let wish = wish.expect("a wish");
        (wish.state, wish.result)
    }
}

#[test]
fn a_letter_for_later_tells_its_time_and_waits_as_a_draft() {
    let there = Computer::new();
    let plan = SendPlan {
        at: hour(300),
        time_zone: chrono_tz::Europe::Prague,
    };
    let mut letter = outgoing("later@example.com", plan.at);
    letter.plan = Some(plan);
    OutboxLog::add(&there.work, hour(1), &letter).expect("planned");
    there.export(&Settings::default());

    let here = Computer::new();
    let queued = here.import(&there, ALL).work.queued;

    assert_eq!(queued.len(), 1);
    assert_eq!((queued[0].plan, queued[0].may_be_out), (Some(plan), false));
    assert_eq!(here.work.next_at().expect("a look"), None);
}

#[test]
fn what_was_sent_over_there_is_never_filed_from_here() {
    let there = Computer::new();
    let mut letter = outgoing("out@example.com", hour(2));
    letter.follow_up = None;
    let id = OutboxLog::add(&there.work, hour(1), &letter).expect("a letter");
    there.sent("out");
    assert_eq!(there.work.unfiled().expect("a look").len(), 1);
    there.export(&Settings::default());

    let here = Computer::new();
    here.import(&there, ALL);

    assert!(here.work.unfiled().expect("a look").is_empty());
    let sent = here.work.outgoing(id).expect("read").expect("a letter");
    assert_eq!(sent.filing, Filing::Done);
    assert!(sent.content.mail.raw.is_empty());
}

#[test]
fn a_draft_that_says_more_than_one_here_comes_along() {
    let words = |file: Option<&str>| Draft {
        subject: "Offer".into(),
        body: "Hello".into(),
        files: file.into_iter().map(attached).collect(),
        ..Draft::default()
    };
    let account = key(1).account().clone();
    let (here, there) = (Computer::new(), Computer::new());
    let write = |computer: &Computer, draft: &Draft| {
        let id = computer.work.create(hour(1), &account, None, draft);
        id.expect("a draft")
    };
    write(&here, &words(Some("old.pdf")));
    let thrown_away = write(&here, &words(None));
    here.work.discard(thrown_away, hour(2)).expect("discarded");
    let own = write(&there, &words(Some("new.pdf")));
    // An identical one waited to go out.
    let waiting = write(&there, &words(None));
    let mut letter = outgoing("waiting@example.com", hour(300));
    letter.draft = Some(waiting);
    OutboxLog::add(&there.work, hour(1), &letter).expect("a letter");
    let copy = ServerCopy {
        account: account.clone(),
        rfc_id: "copy@example.com".into(),
        folder: "INBOX".into(),
        place: Some((7, 1)),
        changed_at: hour(1),
        digest: "none".into(),
    };
    there.work.save_copy(own, &copy).expect("a copy");
    there.export(&Settings::default());

    let added = here.import(&there, ALL).work;

    assert_eq!((added.drafts, added.queued.len()), (2, 1));
    let copies = here.work.copies().expect("read");
    let copies: Vec<_> = copies.iter().flat_map(|draft| &draft.copies).collect();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].place, None, "no number from elsewhere is trusted");
    assert_eq!(here.import(&there, ALL).work.drafts, 0);
}

fn attached(name: &str) -> AttachedFile {
    AttachedFile {
        name: name.into(),
        data: name.into(),
    }
}

#[test]
fn no_newsletter_is_left_twice_and_none_without_a_word_of_the_user() {
    let there = Computer::new();
    there.work.wish(hour(1), &wish("held")).expect("a wish");
    let working = there.work.wish(hour(1), &wish("working")).expect("a wish");
    there.work.begin(working).expect("begins");
    there.write_to_list("out");
    there.sent("out");
    there.write_to_list("unsure");
    there.work.take(hour(2)).expect("a look").expect("a letter");
    there.write_to_list("waiting");
    there.export(&Settings::default());

    let here = Computer::new();
    // The numbers of the letters differ.
    OutboxLog::add(&here.work, hour(1), &outgoing("own@example.com", hour(900))).expect("queued");
    here.work.wish(hour(0), &wish("out")).expect("a wish");
    let added = here.import(&there, ALL).work;

    assert_eq!(added.newsletters, 5);
    assert_eq!(added.drafts, 0, "no letter to a list becomes a draft");
    assert_eq!(here.wish("held"), (UnsubscribeState::Asking, None));
    assert_eq!(here.wish("waiting"), (UnsubscribeState::Asking, None));
    for name in ["working", "unsure"] {
        let (state, result) = here.wish(name);
        assert_eq!(state, UnsubscribeState::Ended, "{name}");
        assert!(matches!(result, Some(UnsubscribeResult::Unclear { .. })));
    }
    let letter = here.wish("out").1.and_then(|result| result.letter());
    let letter = here.work.outgoing(letter.expect("a letter"));
    let letter = letter.expect("read").expect("the letter");
    assert_eq!(letter.content.mail.rfc_id, "out@example.com");
    assert!(here.work.due(now()).expect("a look").is_empty());
    assert_eq!(here.import(&there, ALL).work.newsletters, 0);
}

#[test]
fn a_saved_reply_with_the_same_name_stays_as_it_is_here() {
    let reply = |name: &str, text: &str| SavedReply {
        name: name.into(),
        text: text.into(),
        ..SavedReply::default()
    };
    let (here, there) = (Computer::new(), Computer::new());
    here.replies.add(reply("Offer", "Hello")).expect("added");
    there.replies.add(reply("offer", "Dear")).expect("added");
    there
        .replies
        .add(reply("Thanks", "Thank you"))
        .expect("added");
    there.export(&Settings::default());

    let preview = here.preview(&there);
    here.import(&there, ALL);

    assert_eq!(preview.kept_replies, ["offer"]);
    assert_eq!(preview.new_replies, ["Thanks"]);
    let kept = here.replies.list().expect("replies").0;
    assert_eq!(
        kept,
        [reply("Offer", "Hello"), reply("Thanks", "Thank you")]
    );
}
