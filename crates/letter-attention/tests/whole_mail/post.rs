//! Writes a sample as the bytes that the server of the user would hand out.

use chrono::{DateTime, Utc};

use crate::sample::{Sample, SenderState};

pub const ME: &str = "ops@me.example";
/// The server of the user that takes mail from outside and checks it.
pub const BORDER: &str = "mx.me.example";

const BOUNDARY: &str = "=_measured_mail_boundary";

/// The collections were written for this morning; it is eight o'clock in
/// London, nine in Prague, ten in Kyiv and eleven in Moscow.
pub fn arrival() -> DateTime<Utc> {
    "2026-12-28T08:00:00Z".parse().expect("a date")
}

pub fn raw(sample: &Sample) -> String {
    let (from, domain, id) = (&sample.from, sample.domain(), &sample.id);
    let date = arrival().to_rfc2822();
    let name = one_line(&sample.from_name).replace(['"', '\\'], "'");
    let subject = one_line(&sample.subject);
    let list = if sample.bulk {
        format!(
            "List-ID: <news.{domain}>\nList-Unsubscribe: <https://{domain}/unsubscribe>\n\
             Precedence: bulk\n"
        )
    } else {
        String::new()
    };
    let head = format!(
        "Received: from out.{domain} (out.{domain} [198.51.100.9])\n\
         \tby {BORDER} (Postfix) with ESMTPS id 4XyZ; {date}\n\
         Authentication-Results: {BORDER}; {results}\n\
         From: \"{name}\" <{from}>\nTo: {ME}\nMessage-ID: <{id}@{domain}>\nDate: {date}\n\
         Subject: {subject}\n{list}MIME-Version: 1.0\n",
        results = results(sample),
    );
    let part = |kind: &str, text: &str| {
        format!(
            "Content-Type: text/{kind}; charset=utf-8\nContent-Transfer-Encoding: 8bit\n\n{text}\n"
        )
    };
    let body = match &sample.html {
        None => part("plain", &sample.text),
        Some(html) if sample.text.trim().is_empty() => part("html", html),
        Some(html) => format!(
            "Content-Type: multipart/alternative; boundary=\"{BOUNDARY}\"\n\n\
             --{BOUNDARY}\n{}--{BOUNDARY}\n{}--{BOUNDARY}--\n",
            part("plain", &sample.text),
            part("html", html),
        ),
    };
    (head + &body).replace("\r\n", "\n").replace('\n', "\r\n")
}

/// What the border server found out about the sender.
fn results(sample: &Sample) -> String {
    let (from, domain) = (&sample.from, sample.domain());
    match sample.sender_state {
        SenderState::Proven => {
            format!("dkim=pass header.d={domain}; spf=pass smtp.mailfrom={from}")
        }
        // It did not finish, so nothing speaks against the sender either.
        SenderState::Unconfirmed => format!("dkim=none; spf=temperror smtp.mailfrom={from}"),
        SenderState::Contradicted => {
            format!("dkim=none; spf=fail smtp.mailfrom={from}; dmarc=fail header.from={domain}")
        }
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
