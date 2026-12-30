use chrono::NaiveDate;
use letter_core::{AccountId, ContentMark, MailKind, Place};
use letter_mail::{Chip, Content, FolderRole, SearchQuery, SearchedFolder, Trait, ViewId};
use letter_work::WorkStore;

#[test]
fn a_view_finds_later_what_it_was_kept_for() {
    let store = WorkStore::in_memory().expect("a store");
    let day = NaiveDate::from_ymd_opt(2026, 5, 4).expect("a day");
    let mut query = SearchQuery {
        words: vec!["annual \"report\"".into(), "2026".into()],
        chips: vec![
            Chip::From("Anna: N".into()),
            Chip::To("ops".into()),
            Chip::Person("petr".into()),
            Chip::Account(AccountId::from_address("me@firm.example")),
            Chip::Case("AB-7".into()),
            Chip::Before(day),
            Chip::After(day),
            Chip::In(SearchedFolder::Role(FolderRole::Sent)),
            Chip::In(SearchedFolder::Role(FolderRole::Other)),
            Chip::In(SearchedFolder::Named("Sent".into())),
            Chip::Has(Content::File),
            Chip::Has(Content::Picture),
            Chip::Has(Content::Invitation),
            Chip::Is(Trait::Unread),
            Chip::Is(Trait::OlderUnread),
            Chip::Is(Trait::Starred),
            Chip::Is(Trait::Answered),
            Chip::Is(Trait::Draft),
        ],
        started: None,
    };
    query.chips.extend(Place::ALL.map(Chip::Place));
    query.chips.extend(MailKind::ALL.map(Chip::Type));
    query
        .chips
        .extend(ContentMark::ALL.map(|mark| Chip::Has(Content::Mark(mark))));

    let id = store.add_view("Everything", &query).expect("kept");

    let views = store.views().expect("the views");
    assert_eq!(views[0].id, id);
    assert_eq!(views[0].query.as_ref(), Some(&query));
}

#[test]
fn views_keep_their_order_and_come_back_to_their_place() {
    let store = WorkStore::in_memory().expect("a store");
    let add = |name: &str| store.add_view(name, &SearchQuery::default()).expect("kept");
    let names = || -> Vec<String> {
        let views = store.views().expect("the views");
        views.into_iter().map(|view| view.name).collect()
    };
    let (one, two, _three) = (add("one"), add("two"), add("three"));

    store.order_views(&[two, one]).expect("in order");
    assert_eq!(names(), ["two", "one", "three"]);

    let removed = store.remove_view(one).expect("removed");
    assert_eq!(names(), ["two", "three"]);
    store.restore_view(&removed).expect("restored");
    assert_eq!(names(), ["two", "one", "three"]);
    assert!(store.rename_view(ViewId(99), "nobody").is_err());
}
