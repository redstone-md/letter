//! What the servers of mailboxes from other programs get to see.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui::{Entity, TestAppContext, prelude::*};
use letter_accounts::{Account, Endpoint, Security};
use letter_import::ImportedAccounts;
use letter_settings::Settings;

use super::{AccountForm, import_list::ImportList};
use crate::{app::services::Services, session::Session};

const RIGHT: &str = "right";
const PAUSE: Duration = Duration::from_millis(10);

/// Lets everybody in who says `RIGHT`, and notes every login.
struct Door {
    port: u16,
    logins: Arc<Mutex<Vec<String>>>,
}

impl Door {
    fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let port = listener.local_addr().expect("an address").port();
        let logins = Arc::<Mutex<Vec<String>>>::default();
        let seen = logins.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let seen = seen.clone();
                std::thread::spawn(move || Self::talk(&stream, &seen));
            }
        });
        Self { port, logins }
    }

    fn talk(mut stream: &TcpStream, seen: &Mutex<Vec<String>>) -> std::io::Result<()> {
        stream.write_all(b"* OK ready\r\n")?;
        for line in BufReader::new(stream).lines() {
            let line = line?;
            let (tag, command) = line.split_once(' ').unwrap_or((&line, ""));
            let mut answer = format!("{tag} OK done\r\n");
            if command.starts_with("LOGIN") {
                let words: Vec<_> = command.split('"').collect();
                let (name, password) = (words[1], words[3]);
                seen.lock().expect("the logins").push(name.to_owned());
                // Long enough for somebody to correct a mistake meanwhile.
                std::thread::sleep(PAUSE * 10);
                if password != RIGHT {
                    answer = format!("{tag} NO [AUTHENTICATIONFAILED] failed\r\n");
                }
            } else if command == "CAPABILITY" {
                answer = format!("* CAPABILITY IMAP4rev1\r\n{answer}");
            }
            stream.write_all(answer.as_bytes())?;
        }
        Ok(())
    }

    fn account(&self, address: &str) -> Account {
        let server = |port| Endpoint::new("127.0.0.1", port, Security::Plain, address);
        // Nobody listens for mail that goes out.
        Account::new("Mira", address, server(self.port), server(1)).expect("an account")
    }

    fn asked(&self, name: &str) -> usize {
        let logins = self.logins.lock().expect("the logins");
        logins.iter().filter(|it| *it == name).count()
    }
}

/// Letter that is not empty looks for no other programs by itself.
fn session(known: Account, cx: &mut TestAppContext) -> (tempfile::TempDir, Entity<Session>) {
    cx.executor().allow_parking();
    let home = tempfile::tempdir().expect("a folder");
    let services = Services::in_home(home.path()).expect("services");
    services.accounts.save(known).expect("saved");
    let session = cx.new(|cx| Session::new(Arc::new(services), Settings::default(), cx));
    (home, session)
}

pub(super) fn wait(cx: &mut TestAppContext, mut is_over: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..500 {
        cx.run_until_parked();
        if is_over(cx) {
            return;
        }
        std::thread::sleep(PAUSE);
    }
    panic!("it took too long");
}

#[gpui::test]
fn a_refused_password_is_sent_once(cx: &mut TestAppContext) {
    let door = Door::open();
    let (_home, session) = session(door.account("mira@host.example"), cx);
    let list = cx.new(|cx| ImportList::new(session, cx));
    let type_in = |index: usize, text: &str, cx: &mut TestAppContext| {
        list.update(cx, |list, cx| {
            let field = list.candidates[index].password.clone().expect("a field");
            field.update(cx, |field, cx| field.set_text(text, cx));
        });
    };
    let settle = |cx: &mut TestAppContext| {
        wait(cx, |cx| {
            list.read_with(cx, |list, _| {
                let mut all = list.candidates.iter();
                !all.any(|it| it.is_checking || it.is_queued)
            })
        });
    };
    list.update(cx, |list, cx| {
        let accounts = ["ops@host.example", "eva@host.example"];
        let found = ImportedAccounts {
            source: "Other",
            accounts: accounts.map(|it| door.account(it)).to_vec(),
            ..ImportedAccounts::default()
        };
        list.take_in(vec![Ok(found)], cx);
    });
    type_in(0, "wrong", cx);
    list.update(cx, ImportList::connect);
    settle(cx);
    list.read_with(cx, |list, _| {
        let fault = list.candidates[0].fault.as_ref().expect("a refusal");
        assert!(fault.is_login);
    });

    // The other one is ready now, and the button is pressed again.
    type_in(1, RIGHT, cx);
    list.update(cx, ImportList::connect);
    settle(cx);
    list.update(cx, ImportList::bring_over);
    settle(cx);
    assert_eq!(door.asked("ops@host.example"), 1);
    // Her mail is read as soon as she is let in, which is one more login.
    assert!(door.asked("eva@host.example") >= 1);

    // Another password is worth another question.
    type_in(0, "also wrong", cx);
    list.update(cx, ImportList::connect);
    settle(cx);
    assert_eq!(door.asked("ops@host.example"), 2);
}

#[gpui::test]
fn an_answer_to_a_corrected_password_says_nothing(cx: &mut TestAppContext) {
    let door = Door::open();
    let known = door.account("mira@host.example");
    let (_home, session) = session(known.clone(), cx);
    let form = cx.new(|cx| AccountForm::new(session, cx));
    let type_in = |text: &str, form: &mut AccountForm, cx: &mut gpui::Context<AccountForm>| {
        form.password
            .update(cx, |field, cx| field.set_text(text, cx));
    };
    form.update(cx, |form, cx| {
        form.begin_with(&known, None, cx);
        type_in("wrong", form, cx);
        form.connect(cx);
        assert!(form.is_checking);
    });
    wait(cx, |_| door.asked("mira@host.example") == 1);
    form.update(cx, |form, cx| type_in("better", form, cx));
    cx.run_until_parked();
    std::thread::sleep(PAUSE * 30);
    cx.run_until_parked();
    form.read_with(cx, |form, _| {
        assert!(!form.is_checking);
        assert!(form.refusal.is_none(), "the old password was refused");
    });
}

#[gpui::test]
fn a_taken_over_server_keeps_the_encryption_of_its_unusual_port(cx: &mut TestAppContext) {
    let known = Door::open().account("mira@host.example");
    let (_home, session) = session(known.clone(), cx);
    let form = cx.new(|cx| AccountForm::new(session, cx));
    let mut other = known;
    other.smtp = Endpoint::new(
        "mail.host.example",
        2525,
        Security::StartTls,
        &other.smtp.username,
    );
    form.update(cx, |form, cx| {
        form.begin_with(&other, None, cx);
        let account = form.account(cx).expect("an account");
        assert_eq!(account.smtp, other.smtp);
    });
}
