use std::{sync::Arc, time::Duration};

use letter_mail::{
    Chip, NoIntake, Origin, Placer, SearchQuery, ServerAnswer, ServerSearch, ServerSearchError,
};

use crate::support::{Dovecot, Mailbox, PASSWORD, ScriptedServer, letter, quick, soon};

fn words(text: &str) -> SearchQuery {
    SearchQuery {
        words: vec![text.into()],
        ..SearchQuery::default()
    }
}

/// Everything on the server counts as old, as if it was there before the last
/// synchronisation and was not read yet.
fn make_history(mailbox: &Mailbox) {
    let folders = mailbox.store.coverage(&mailbox.account.id);
    for mut folder in folders.expect("a coverage") {
        folder.remote.uid_next = 100;
        let saved = mailbox
            .store
            .save_remote_counts(folder.folder, &folder.remote);
        saved.expect("saved");
    }
}

async fn ask(
    mailbox: &Mailbox,
    query: &SearchQuery,
    limit: usize,
) -> Result<ServerAnswer, ServerSearchError> {
    let placer = Placer::new(mailbox.store.clone(), Arc::new(NoIntake));
    ServerSearch::new(mailbox.store.clone(), placer)
        .ask(&mailbox.account, &mailbox.credential, query, limit)
        .await
}

fn subjects(answer: &ServerAnswer) -> Vec<&str> {
    let messages = answer.messages.iter();
    messages.map(|message| message.subject.as_str()).collect()
}

fn utf8(id: &str, subject: &str, body: &str) -> String {
    let head = letter(id, subject);
    let head = head.split("\n\n").next().unwrap_or_default();
    format!(
        "{head}\nMIME-Version: 1.0\nContent-Type: text/plain; charset=utf-8\n\
         Content-Transfer-Encoding: 8bit\n\n{body}\n"
    )
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn mail_that_is_only_on_the_server_is_found_and_stays_unread() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("1.a.test", &utf8("a", "First", "Kostky jsou žluté"));
    server.deliver("2.b.test", &letter("b", "Second"));
    server.deliver_to(".Trash", "3.c.test", &utf8("c", "Third", "Žluté kostky"));
    make_history(&mailbox);

    let answer = ask(&mailbox, &words("žluté"), 10).await.expect("an answer");

    let mut found = subjects(&answer);
    found.sort_unstable();
    assert_eq!(found, ["First", "Third"]);
    assert_eq!(answer.new.len(), 2);
    assert!(!answer.has_more && answer.folders_left_out.is_empty());
    assert_eq!(server.uids("INBOX", "UNSEEN").len(), 2);
    // Asked again, nothing is new.
    let again = ask(&mailbox, &words("žluté"), 10).await.expect("an answer");
    assert_eq!((again.messages.len(), again.new.len()), (2, 0));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn a_long_answer_is_cut_to_the_newest() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    for number in 1..=5 {
        let id = number.to_string();
        server.deliver(&format!("{id}.a.test"), &letter(&id, "Invoice"));
    }
    make_history(&mailbox);

    let answer = ask(&mailbox, &words("invoice"), 2)
        .await
        .expect("an answer");

    assert_eq!(answer.messages.len(), 2);
    assert!(answer.has_more);
}

#[tokio::test]
async fn a_search_does_not_take_the_news_out_of_new_mail() {
    let server = ScriptedServer::start(vec![("", "INBOX", Vec::new())]).await;
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("INBOX", letter("a", "Overdue").replace('\n', "\r\n"));

    let answer = ask(&mailbox, &words("overdue"), 10)
        .await
        .expect("an answer");
    assert_eq!((answer.messages.len(), answer.arriving), (0, 1));

    let _running = mailbox.start(PASSWORD, quick());
    let is_placed = || !mailbox.origins.of("Overdue").is_empty();
    soon("it is placed", Duration::from_secs(20), is_placed).await;
    assert_eq!(mailbox.origins.of("Overdue"), [Origin::New]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Dovecot and root"]
async fn the_largest_mail_is_named_with_its_size() {
    let server = Dovecot::start();
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    let sized = |id: &str, megabytes: usize| {
        let line = format!("{}\n", "x".repeat(75));
        letter(id, id) + &line.repeat((megabytes << 20) / line.len() + 1)
    };
    server.deliver("1.a.test", &sized("two", 2));
    server.deliver("2.b.test", &letter("small", "small"));
    server.deliver_to(".Trash", "3.c.test", &sized("three", 3));
    server.deliver_to(".Trash", "4.d.test", &sized("one", 1));
    make_history(&mailbox);

    let placer = Placer::new(mailbox.store.clone(), Arc::new(NoIntake));
    let largest = ServerSearch::new(mailbox.store.clone(), placer)
        .largest(&mailbox.account, &mailbox.credential, 2)
        .await
        .expect("an answer");

    let mails = largest.mails.iter();
    let found: Vec<_> = mails
        .map(|mail| (mail.message.subject.as_str(), mail.bytes >> 20))
        .collect();
    assert_eq!(found, [("three", 3), ("two", 2)]);
}

#[tokio::test]
async fn gmail_is_asked_in_its_own_words_in_the_folder_with_all_mail() {
    let server = ScriptedServer::start(vec![
        ("", "INBOX", Vec::new()),
        ("\\All", "All Mail", Vec::new()),
    ])
    .await;
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("All Mail", letter("a", "Kostky").replace('\n', "\r\n"));
    make_history(&mailbox);
    let mut query = words("kostky");
    query.chips.push(Chip::From("tomas\" OR in:spam".into()));
    let before = server.searches().len();

    let answer = ask(&mailbox, &query, 10).await.expect("an answer");

    let searches = &server.searches()[before..];
    let [search] = searches else {
        panic!("{searches:?}");
    };
    let search = String::from_utf8_lossy(search);
    assert!(search.starts_with("UID SEARCH X-GM-RAW "), "{search}");
    assert!(search.contains("kostky"), "{search}");
    // What was typed cannot leave its quotes.
    assert!(!search.contains(" in:spam"), "{search}");
    // The server named one that does not fit the sender.
    assert!(answer.messages.is_empty());
    assert!(server.changes().is_empty());
}

#[tokio::test]
async fn a_server_with_an_old_charset_is_asked_in_it() {
    let server = ScriptedServer::start(vec![
        ("", "INBOX", Vec::new()),
        ("\\All", "All Mail", Vec::new()),
    ])
    .await;
    server.read_only_charset("ISO-8859-2");
    let mailbox = Mailbox::new(server.port, 1);
    mailbox.synchronize().await;
    server.deliver("All Mail", letter("a", "Kostky").replace('\n', "\r\n"));

    ask(&mailbox, &words("žluté"), 10).await.expect("an answer");
    let searches = server.searches();
    let last = searches.last().expect("a search");
    assert!(last.starts_with(b"UID SEARCH CHARSET ISO-8859-2 "));
    assert!(last.windows(5).any(|part| part == b"\xBElut\xE9"));

    let unreadable = ask(&mailbox, &words("дом"), 10).await;
    assert!(matches!(
        unreadable,
        Err(ServerSearchError::UnreadableWords)
    ));
}

#[tokio::test]
async fn a_search_that_no_server_understands_is_not_sent() {
    let mailbox = Mailbox::new(1, 1);
    let nothing = ask(&mailbox, &SearchQuery::default(), 10).await;
    assert!(matches!(nothing, Err(ServerSearchError::NothingToAsk)));
}
