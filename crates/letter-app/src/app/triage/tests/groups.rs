//! Notices and newsletters put together, over the same stores.

use letter_attention::{IncidentWatch, Target};

use super::*;
use crate::app::{
    groups::{GroupReader, Groups, Standing, StreamState},
    triage::Consent,
};
use crate::session::attention_state::UnclearEntry;

const SHOP: &str = "Lamp Shop <news@lamp-shop.example>";

fn read(bench: &Bench, desk: &Arc<Desk>) -> Groups {
    let reader = GroupReader::new(bench.store.clone(), bench.work.clone(), desk.clone());
    reader.read(Utc::now()).expect("groups")
}

#[test]
fn an_open_trouble_comes_first_and_every_mail_is_counted_once() {
    let bench = Bench::new();
    let desk = Arc::new(bench.start());
    for (name, hours) in [("db-2", 2), ("web-1", 3)] {
        for number in 0..4 {
            let begin = TimeDelta::hours(hours + 20 * number);
            let text = format!("The server {name} is not reachable.");
            bench.receive(HOST, &format!("Server {name} is down"), &text, begin);
            if name == "db-2" && number == 0 {
                continue;
            }
            let end = begin - TimeDelta::minutes(9);
            let text = format!("The server {name} is reachable again.");
            bench.receive(HOST, &format!("Server {name} is up"), &text, end);
        }
    }
    desk.catch_up().expect("caught up");
    IncidentWatch::new(bench.work.clone())
        .check(Utc::now())
        .expect("checked");
    let groups = read(&bench, &desk);
    let first = &groups.notices[0];
    assert!(first.title.contains("db-2"), "{groups:#?}");
    assert!(matches!(first.state, Some(StreamState::Trouble { .. })));
    assert_eq!(first.mails.len(), 7);
    assert_eq!(first.usual, Some(TimeDelta::minutes(9)));
    let web = groups.notices.iter().find(|it| it.title.contains("web-1"));
    let web = web.expect("the other server");
    assert!(matches!(web.state, Some(StreamState::Normal { .. })));
    assert_eq!((web.mails.len(), web.this_week()), (8, 8));
    // The invoices of the provider are the third group, and no state.
    let rest = groups.notices.iter().filter(|it| it.state.is_none());
    assert!(rest.map(|it| it.mails.len()).all(|count| count == 4));
}

#[test]
fn a_newsletter_becomes_quiet_as_a_group_and_visible_again() {
    let bench = Bench::new();
    let desk = Arc::new(bench.start());
    let issue = |number: i64| {
        let head = format!(
            "Lamps of the week {number}\r\nList-Id: <weekly.lamp-shop.example>\r\n\
             List-Unsubscribe: <https://lamp-shop.example/off>\r\nPrecedence: bulk"
        );
        let text = format!("Lamp number {number} is here. Read more in the shop.");
        bench.receive(SHOP, &head, &text, TimeDelta::days(number))
    };
    let issues: Vec<_> = (1..=5).map(issue).collect();
    desk.catch_up().expect("caught up");
    let groups = read(&bench, &desk);
    let [news] = &groups.newsletters[..] else {
        panic!("{:#?}", groups.newsletters);
    };
    assert_eq!((news.mails, news.opened, news.in_a_month()), (5, 0, 2));
    assert_eq!(news.newest, issues[0]);
    assert_eq!(news.standing, Standing::Undecided);
    let list = Target::Newsletter("<weekly.lamp-shop.example>".into());
    assert_eq!(news.target, list);

    let preview = desk.rehearser.rehearse(news.newest).expect("a preview");
    let preview = preview.expect("the mail is here");
    assert_eq!(preview.consent, Consent::Newsletter(list));
    let quiet = preview.texts.iter().map(|text| text.quiet()).sum::<usize>();
    assert_eq!(quiet, 5);
    let id = desk.decisions.agree(&preview.consent, None);
    let id = id.expect("agreed");
    // It is said at once, not after every mail was judged again.
    let standing = &read(&bench, &desk).newsletters[0].standing;
    assert!(matches!(standing, Standing::Applying(_)), "{standing:?}");
    desk.catch_up().expect("caught up");
    assert!(issues.iter().all(|id| bench.place(*id) == Place::Quiet));
    let standing = &read(&bench, &desk).newsletters[0].standing;
    assert!(matches!(standing, Standing::Quiet(_)));

    desk.decisions.undo_decision(id).expect("undone");
    desk.catch_up().expect("caught up");
    assert!(issues.iter().all(|id| bench.place(*id) != Place::Quiet));
    assert_eq!(
        read(&bench, &desk).newsletters[0].standing,
        Standing::Undecided
    );
}

/// The first mail of a new sender stands among all that is new. The ones that
/// follow are no news, and that first one is no line of its own.
#[test]
fn a_repeated_notice_is_one_line_of_unclear_with_its_first_mail() {
    let bench = Bench::new();
    let desk = bench.start();
    let from = "Camera Yard <camera@yard.example>";
    for number in 1..=5 {
        let text = format!("The camera has seen movement by the gate. Picture {number} is stored.");
        let ago = TimeDelta::hours(60 - 9 * number);
        bench.receive(from, "Camera report", &text, ago);
        desk.catch_up().expect("caught up");
    }
    let unclear = bench.board(None).unclear;
    let lines = unclear.entries.iter();
    let lines = lines.filter(|line| line.rows[0].address == "camera@yard.example");
    let lines: Vec<_> = lines.map(|line| line.rows.len()).collect();
    assert_eq!(lines, [5]);
}

/// Below "6 different texts" nobody would see the one that matters.
#[test]
fn a_noticed_mail_leaves_the_line_of_those_that_begin_alike() {
    const FALL: &str = "Grandmother fell on the stairs and an ambulance took her to hospital.";
    let bench = Bench::new();
    let desk = bench.start();
    let news = [
        "The lamp in hall 4 was replaced by a new one.",
        "The door of the garage was painted green.",
        "The carpet in the lobby was cleaned.",
        FALL,
        "The plants on the roof have been watered.",
        "The clock in the hall shows the right time.",
    ];
    for (number, text) in (0..).zip(news) {
        let ago = TimeDelta::hours(30 - number);
        bench.receive(HOST, &format!("House news {number}"), text, ago);
    }
    desk.catch_up().expect("caught up");
    let unclear = bench.board(None).unclear;
    let has_fall = |line: &&UnclearEntry| line.rows.iter().any(|row| row.preview == FALL);
    let line = unclear.entries.iter().find(has_fall).expect("in sight");
    assert_eq!(line.rows.len(), 1, "{line:#?}");
}
