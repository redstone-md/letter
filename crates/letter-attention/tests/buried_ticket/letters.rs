//! What an invented provider and invented strangers write.

use chrono::{DateTime, Utc};
use letter_core::{Address, Alternative, AlternativeKind, Hop, Link, MessageContent, TraceLine};

use crate::world::{BORDER, ME, hour};

pub const HOST: &str = "support@host-nord.example";

/// One template of a ticket: a number, a date in 24 hours and a loss.
pub struct Template {
    pub language: &'static str,
    subject: &'static str,
    text: &'static str,
}

impl Template {
    pub fn letter(&self, number: &str, at: DateTime<Utc>) -> Letter {
        let [subject, text] = [self.subject, self.text].map(|text| text.replace("NUMBER", number));
        let mut letter = Letter::new(HOST, at, &subject, &text);
        letter.content.auto_submitted = Some("auto-generated".into());
        letter
    }
}

/// The languages whose words Letter knows.
pub const TICKETS: [Template; 4] = [
    Template {
        language: "en",
        subject: "Abuse report [Ticket#NUMBER]",
        text: "Dear customer,\n\nwe have received an abuse report about your server web-1. Please \
               send us your statement within 24 hours. If we do not hear from you, the IP address \
               may be locked.\n\nKind regards\nHost Nord",
    },
    Template {
        language: "ru",
        subject: "Жалоба на сервер [Тикет №NUMBER]",
        text: "Здравствуйте!\n\nМы получили жалобу на ваш сервер web-1. Просим прислать ответ в \
               течение 24 часов. Если вы не ответите, IP-адрес будет заблокирован.\n\nС \
               уважением,\nHost Nord",
    },
    Template {
        language: "uk",
        subject: "Скарга на сервер [Тікет №NUMBER]",
        text: "Вітаємо!\n\nМи отримали скаргу на ваш сервер web-1. Просимо надіслати відповідь \
               протягом 24 годин. Якщо ви не відповісте, IP-адресу буде заблоковано.\n\nЗ \
               повагою,\nHost Nord",
    },
    Template {
        language: "cs",
        subject: "Stížnost na server [Ticket#NUMBER]",
        text: "Dobrý den,\n\nobdrželi jsme stížnost na váš server web-1. Pošlete nám prosím \
               vyjádření do 24 hodin. Pokud neodpovíte, IP adresa bude zablokována.\n\nS \
               pozdravem\nHost Nord",
    },
];

/// Letter has no words for these. They do not name a server either.
pub const FOREIGN: [Template; 3] = [
    Template {
        language: "de",
        subject: "Missbrauchsmeldung NUMBER",
        text: "Sehr geehrter Kunde,\n\nuns liegt eine Beschwerde zu Ihrem System vor. Bitte \
               antworten Sie bis morgen, sonst sperren wir die Adresse.\n\nMit freundlichen \
               Grüßen\nHost Nord",
    },
    Template {
        language: "pl",
        subject: "Zgłoszenie nadużycia NUMBER",
        text: "Szanowny Kliencie,\n\notrzymaliśmy skargę dotyczącą Państwa systemu. Prosimy o \
               odpowiedź do jutra, w przeciwnym razie zablokujemy adres.\n\nZ poważaniem\nHost Nord",
    },
    Template {
        language: "hu",
        subject: "Visszaélés bejelentése NUMBER",
        text: "Tisztelt Ügyfelünk!\n\nPanasz érkezett az Ön rendszerével kapcsolatban. Kérjük, \
               válaszoljon holnapig, különben letiltjuk a címet.\n\nÜdvözlettel\nHost Nord",
    },
];

/// Thirty attacks in a month, each with its beginning and its end.
pub fn notices() -> Vec<Letter> {
    let one = |number: i64| {
        let address = format!("192.0.2.{number}");
        let at = hour(number * 24);
        let started = format!(
            "We have detected an attack on IP address {address}. Traffic is now filtered. No \
             action is needed on your side."
        );
        let ended = format!(
            "The attack on IP address {address} has ended. The situation is back to normal."
        );
        [
            Letter::new(HOST, at, &format!("Attack detected on {address}"), &started),
            Letter::new(
                HOST,
                at + chrono::TimeDelta::minutes(9),
                &format!("End of the attack on {address}"),
                &ended,
            ),
        ]
    };
    (0..30).flat_map(one).collect()
}

/// One message as it lies in the mailbox.
#[derive(Clone)]
pub struct Letter {
    pub content: MessageContent,
    pub at: DateTime<Utc>,
    pub is_outgoing: bool,
    /// The mails of its thread, the user's own ones marked.
    pub thread: Vec<Letter>,
    pub is_spam: bool,
    /// The provider put it there.
    pub is_in_spam_folder: bool,
}

impl Letter {
    /// Signed by the domain of its sender, as the user's server confirms.
    pub fn new(from: &str, at: DateTime<Utc>, subject: &str, text: &str) -> Self {
        let domain = from.rsplit('@').next().unwrap_or_default();
        let signed =
            format!("{BORDER}; dkim=pass header.d={domain}; spf=pass smtp.mailfrom={from}");
        Self {
            content: MessageContent {
                message_id: Some(format!("{}.{}@{domain}", at.timestamp(), subject.len())),
                from: vec![Address::new("", from)],
                to: vec![Address::new("Alex Novak", ME)],
                subject: subject.into(),
                written_at: Some(at),
                trace: vec![
                    TraceLine::Received(Hop {
                        by: Some(BORDER.into()),
                        from: Some(format!("out.{domain}")),
                        address: "198.51.100.9".parse().ok(),
                        at: Some(at),
                    }),
                    TraceLine::Results(signed),
                ],
                alternatives: vec![Alternative::whole(AlternativeKind::Plain, text)],
                ..MessageContent::default()
            },
            at,
            is_outgoing: false,
            thread: Vec::new(),
            is_spam: false,
            is_in_spam_folder: false,
        }
    }

    /// The server found neither a signature nor a permitted address.
    pub fn unproven(mut self) -> Self {
        self.content.trace.truncate(1);
        let nothing = format!("{BORDER}; dkim=none; spf=none smtp.mailfrom=x.example");
        self.content.trace.push(TraceLine::Results(nothing));
        self
    }

    pub fn link(mut self, target: &str) -> Self {
        self.content.alternatives[0].links.push(Link {
            target: target.into(),
            label: "here".into(),
        });
        self
    }

    pub fn answering(mut self, earlier: &Self) -> Self {
        self.thread.clone_from(&earlier.thread);
        self.thread.push(earlier.clone());
        self
    }
}
