//! Notices and newsletters put together, over the same stores.

use letter_attention::{IncidentWatch, Target};

use super::*;
use crate::app::{
    groups::{GroupReader, Groups, Standing, StreamState},
    triage::Consent,
};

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
