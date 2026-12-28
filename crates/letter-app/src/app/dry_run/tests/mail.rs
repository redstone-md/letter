//! Invented mail: a ticket among notices, people, spam and an answer.

use chrono::{TimeDelta, Utc};

use super::server::{Recorded, USER};

pub const TICKET: &str = "Copyright complaint, web-1";
pub const STRANGER: &str = "service@pay-service-help.example";

const HOST: &str = "Host Nord <support@host-nord.example>";

struct Mail<'a> {
    from: &'a str,
    subject: &'a str,
    text: &'a str,
    /// Hours since it arrived.
    ago: i64,
    is_proven: bool,
}

impl Mail<'_> {
    fn put(&self, server: &Recorded, folder: &str) {
        let at = Utc::now() - TimeDelta::hours(self.ago);
        let date = at.to_rfc2822();
        let domain = self.from.trim_end_matches('>');
        let domain = domain.rsplit_once('@').expect("an address").1;
        let raw = format!(
            "Received: from out.{domain} (out.{domain} [198.51.100.9])\r\n\
             \tby mx.letter.test with ESMTPS id 4XyZ; {date}\r\n\
             Authentication-Results: mx.letter.test; dkim={result} header.d={domain}\r\n\
             From: {from}\r\nTo: {USER}\r\nDate: {date}\r\n\
             Message-ID: <{ago}.{length}@{domain}>\r\nSubject: {subject}\r\n\
             Content-Type: text/plain; charset=utf-8\r\n\r\n{text}\r\n",
            result = if self.is_proven { "pass" } else { "fail" },
            from = self.from,
            ago = self.ago,
            length = self.subject.len(),
            subject = self.subject,
            text = self.text,
        );
        server.deliver(folder, at, &raw);
    }
}

pub fn deliver_all(server: &Recorded) {
    let proven = |from, subject, text, ago| Mail {
        from,
        subject,
        text,
        ago,
        is_proven: true,
    };
    for days in [80, 60, 40, 20] {
        let text = "Your invoice is in your account. No action is needed.";
        proven(HOST, "Invoice", text, days * 24).put(server, "INBOX");
    }
    for hours in [30, 29, 28, 27, 26, 25] {
        let text = "An attack was detected. The traffic is filtered.";
        proven(HOST, "Attack on web-1", text, hours).put(server, "INBOX");
    }
    let text = "Please send us your statement within 48 hours. \
                If we do not hear from you, the IP address may be locked.";
    proven(HOST, TICKET, text, 24).put(server, "INBOX");
    let own = format!("Mira <{USER}>");
    let text = "The offer is attached. Does the date suit you?";
    proven(&own, "Offer", text, 50).put(server, "Sent");
    let text = "Notes from the meeting, for the archive.";
    proven("Olena <olena@hotel.example>", "Notes", text, 700).put(server, "Projects");
    let unproven = |from, subject, text, ago, folder| {
        let mail = Mail {
            from,
            subject,
            text,
            ago,
            is_proven: false,
        };
        mail.put(server, folder);
    };
    let forger = format!("\"<img src=//192.0.2.1/x>\" <{STRANGER}>");
    let text = "Your account will be suspended within 24 hours. Sign in now.";
    unproven(&forger, "Your account", text, 5, "INBOX");
    let text = "You have won a bonus in our casino.";
    unproven("Win <win@casino.example>", "Bonus", text, 6, "Junk");
    server.mark(TICKET, "\\Flagged");
    server.mark("Invoice", "\\Seen");
}
