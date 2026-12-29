//! Letters for later, newsletters and saved replies on another computer.

use letter_core::BulkMarks;
use letter_mail::{
    NewUnsubscribe, Newsletter, OutboxLog, SendPlan, SendResult, UnsubscribeLog, UnsubscribeResult,
    UnsubscribeState,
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
