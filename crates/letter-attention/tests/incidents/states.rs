//! What single notices say.

use letter_attention::{ServiceState::*, Topic::*};

use crate::world::{Desk, Notice};

/// The two notices of a pair have the same topic and thing.
#[test]
fn starts_and_ends_are_paired_in_four_languages() {
    let desk = Desk::new();
    let pairs = [
        (
            (Attack, "192.0.2.14"),
            [
                (
                    "Attack detected on 192.0.2.14",
                    "We detected an attack on 192.0.2.14 from 203.0.113.7. We will tell you when the attack is over.",
                ),
                (
                    "Attack on 192.0.2.14: back to normal",
                    "An attack was detected at 12:00. The attack that started at 12:00 has ended.",
                ),
            ],
        ),
        (
            (Attack, "192.0.2.14"),
            [
                (
                    "Обнаружена атака на 192.0.2.14",
                    "Трафик фильтруется. Мы напишем, когда атака закончится.",
                ),
                ("Атака на 192.0.2.14 прекратилась", "Трафик снова в норме."),
            ],
        ),
        (
            (Attack, "192.0.2.14"),
            [
                ("Виявлено атаку на 192.0.2.14", "Трафік фільтрується."),
                ("Атака на 192.0.2.14 завершилася", "Дякуємо за терпіння."),
            ],
        ),
        (
            (Attack, "192.0.2.14"),
            [
                (
                    "Zjištěn útok na 192.0.2.14",
                    "Provoz filtrujeme. Až útok skončí, napíšeme.",
                ),
                (
                    "Konec útoku na 192.0.2.14",
                    "Útok skončil. Provoz je opět v pořádku.",
                ),
            ],
        ),
        (
            (Outage, "web-1.me.example"),
            [
                (
                    "web-1.me.example is DOWN",
                    "The host does not respond since 10:02.",
                ),
                (
                    "web-1.me.example is UP",
                    "It was down for 5 minutes and is now reachable.",
                ),
            ],
        ),
        (
            (Outage, "my shop"),
            [
                ("Monitor is DOWN: My shop", "Reason: connection timeout."),
                (
                    "Monitor is UP: My shop",
                    "The monitor is back up. It was down for 3 minutes.",
                ),
            ],
        ),
        (
            (Outage, "db-2"),
            [
                ("db-2 недоступен", "Сервер не отвечает."),
                ("db-2 снова доступен", "Сервер был недоступен 4 минуты."),
            ],
        ),
        (
            (Outage, "db-2"),
            [
                ("db-2 недоступний", "Сервер не відповідає."),
                ("db-2 знову працює", "Зв'язок відновлено."),
            ],
        ),
        (
            (Outage, "db-2"),
            [
                ("Server db-2 neodpovídá", "Server je nedostupný."),
                ("Server db-2 opět funguje", "Spojení bylo obnoveno."),
            ],
        ),
        (
            (Outage, "web-1/http"),
            [
                (
                    "[FIRING] web-1/HTTP is down",
                    "Host: web-1\nCheck again in five minutes.",
                ),
                ("[RESOLVED] web-1/HTTP is down", "Host: web-1"),
            ],
        ),
        (
            (Check, "web-1/disk"),
            [
                (
                    "** PROBLEM Service Alert: web-1/Disk is CRITICAL **",
                    "Info: 95% used",
                ),
                (
                    "** RECOVERY Service Alert: web-1/Disk is OK **",
                    "Info: 40% used",
                ),
            ],
        ),
        (
            (Check, "alex/shop ci main"),
            [
                (
                    "[alex/shop] Run failed: CI - main (4be71c2)",
                    "2 jobs failed.",
                ),
                (
                    "[alex/shop] Run succeeded: CI - main (91fe03a)",
                    "All jobs passed.",
                ),
            ],
        ),
        (
            (Check, "бухгалтерии"),
            [
                (
                    "Резервное копирование бухгалтерии не удалось",
                    "Ошибка копирования, код 12.",
                ),
                (
                    "Резервное копирование бухгалтерии успешно завершено",
                    "Создано копий: 1.",
                ),
            ],
        ),
        (
            (Check, "účetnictví"),
            [
                ("Záloha účetnictví selhala", "Na disku není místo."),
                ("Záloha účetnictví úspěšně dokončena", "Vše je hotovo."),
            ],
        ),
    ];
    for ((topic, object), notices) in pairs {
        for ((subject, text), state) in notices.into_iter().zip([Trouble, Normal]) {
            let read = desk.state(&Notice::new(0, subject, text));
            let read = read.unwrap_or_else(|| panic!("nothing in {subject:?}"));
            assert_eq!(
                (read.topic, read.state, read.object.as_str()),
                (topic, state, object),
                "{subject}"
            );
        }
    }
}

/// An end that is none would hide a trouble. "No state" keeps a mail in sight.
#[test]
fn what_is_not_a_fact_ends_nothing() {
    let desk = Desk::new();
    let texts = [
        "The attack on 192.0.2.14 has not ended.",
        "The attack on 192.0.2.14 is not over yet.",
        "We will tell you when the attack on 192.0.2.14 has ended.",
        "Has the attack on 192.0.2.14 ended?",
        "The attack on 192.0.2.14 ended but started again.",
        "If the attack on 192.0.2.14 is over, no action is needed.",
        "Атака на 192.0.2.14 не прекратилась.",
        "Когда атака на 192.0.2.14 закончится, мы напишем.",
        "Атака на 192.0.2.14 ще не завершилася.",
        "Útok na 192.0.2.14 ještě neskončil.",
        "Až útok na 192.0.2.14 skončí, dáme vědět.",
        "web-1 recovered, but web-1 is down again.",
        "web-1 is not back to normal.",
        "The backup of web-1 was not successful.",
        "Please back up web-1 today.",
        "The new version is available for web-1.",
        "The attack on 192.0.2.14 is stronger: over 12 Gbit/s.",
        "The attack on 192.0.2.14 lasts for over an hour.",
        "The attack on 192.0.2.14 is almost over.",
        "The attack on 192.0.2.14 ended an hour ago and began again.",
        "An end of the attack on 192.0.2.14 is not in sight.",
        "Конец атаки на 192.0.2.14 пока не виден.",
        "Атака на 192.0.2.14 почти прекратилась.",
        "Útok na 192.0.2.14 téměř skončil.",
        "Traffic normally sent to 192.0.2.14 during the attack is dropped.",
        "The connection to web-1 is partially restored.",
    ];
    let titles = [
        "DDoS attack on 192.0.2.14 over 12 Gbit/s",
        "Up to 40 Gbps attack on 192.0.2.14",
        "Up to 3 checks failed on web-1",
        "Fixed IP 192.0.2.14 is down",
        "Fixed attack rules for 192.0.2.14",
        "Online shop web-1 is down",
        "Recovery of web-1 failed",
    ];
    let texts = texts.map(|text| ("News about your service", text));
    for (subject, text) in texts.into_iter().chain(titles.map(|title| (title, ""))) {
        let read = desk.state(&Notice::new(0, subject, text));
        let is_end = read.as_ref().is_some_and(|read| read.state == Normal);
        assert!(!is_end, "{subject}, {text}: {read:?}");
    }
}

/// A mail about two things, two states or no thing has none (5.5, item 7).
#[test]
fn a_mail_about_more_than_one_thing_has_no_state() {
    let desk = Desk::new();
    let mails = [
        ("web-1 and web-2 are down", ""),
        ("web-1 is down", "web-2 is up again."),
        (
            "Attack detected",
            "An attack on 192.0.2.14 and 192.0.2.15 was detected.",
        ),
        (
            "Backup finished",
            "Backup of web-1 failed. Backup of web-2 passed.",
        ),
        ("Attack detected", "We are filtering the traffic."),
        ("Re: web-1 is down", "I look at it now."),
        (
            "3 failed login attempts on web-1",
            "Somebody tried to sign in.",
        ),
        ("Lunch", "The lift on floor 2 is slow, slow down."),
    ];
    for (subject, text) in mails {
        let read = desk.state(&Notice::new(0, subject, text));
        assert!(read.is_none(), "{subject}: {read:?}");
    }
}

#[test]
fn hostile_text_is_read_without_harm() {
    let desk = Desk::new();
    for piece in [
        "attack ",
        "web-1 is down ",
        "192.0.2.14 ",
        "🟥/[(:.",
        "не ",
        "-/:#",
        "attack ended ",
        "web-1 is up and ",
    ] {
        let text = piece.repeat(40_000);
        let mut notice = Notice::new(0, &text, &text);
        notice
            .subject
            .truncate(notice.subject.floor_char_boundary(20_000));
        desk.state(&notice);
    }
}
