//! What servers added on the way: hops and the results of their checks.

use chrono::{DateTime, Utc};
use letter_core::{Hop, TraceLine};
use mail_parser::{Headers, Host, Received};

use super::{
    headers::{date_of, unfold},
    reading::Reading,
};

/// The user's own server stands at the top, so later lines matter less.
const MAX_LINES: usize = 200;

/// The trace of a message, top to bottom.
pub(super) fn trace_of(headers: Headers<'_>, reading: &mut Reading) -> Vec<TraceLine> {
    let lines = headers.iter().filter_map(|header| {
        let value = || unfold(header.raw_value());
        Some(match header.raw_name().to_ascii_lowercase().as_str() {
            "received" => {
                TraceLine::Received(header.value().as_received().map(hop_of).unwrap_or_default())
            }
            "authentication-results" => TraceLine::Results(value()),
            "received-spf" => TraceLine::Spf(value()),
            "dkim-signature" => TraceLine::Dkim(value()),
            _ => return None,
        })
    });
    reading.take(lines, MAX_LINES)
}

/// When the user's server took the message. Only the topmost line can tell;
/// the sender may have written the others.
pub(super) fn arrival_in(trace: &[TraceLine]) -> Option<DateTime<Utc>> {
    trace.iter().find_map(|line| match line {
        TraceLine::Received(hop) => Some(hop.at),
        _ => None,
    })?
}

fn hop_of(line: Received<'_>) -> Hop {
    let name = |host: Option<Host<'_>>| match host? {
        Host::Name(name) => Some(name.trim_end_matches('.').to_lowercase()),
        Host::IpAddr(address) => Some(address.to_string()),
    };
    Hop {
        by: name(line.by()),
        from: name(line.from()),
        address: line.from_ip(),
        at: line.date().and_then(date_of),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};
    use letter_core::TraceLine;

    use crate::{MimeParser, ReadStage};

    #[test]
    fn the_trace_keeps_its_order_and_gives_the_arrival() {
        let raw = "Authentication-Results: mx.example.com;\r\n\tspf=pass\r\n\
            Received: from relay.example.net (relay.example.net [192.0.2.7])\r\n\
            \tby MX.example.com; Mon, 28 Dec 2026 09:00:00 +0000\r\n\
            Authentication-Results: forged.example; dkim=pass\r\n\
            From: ann@example.net\r\nDate: Mon, 28 Dec 2026 02:00:00 +0000\r\n\r\nHi";

        let message = MimeParser
            .parse(raw.as_bytes(), None, ReadStage::Complete)
            .expect("a message");

        let [
            TraceLine::Results(own),
            TraceLine::Received(hop),
            TraceLine::Results(_),
        ] = message.content.trace.as_slice()
        else {
            panic!("{:?}", message.content.trace);
        };
        assert_eq!(own, "mx.example.com; spf=pass");
        assert_eq!(hop.by.as_deref(), Some("mx.example.com"));
        assert_eq!(hop.address, "192.0.2.7".parse().ok());
        let arrived: DateTime<Utc> = "2026-12-28T09:00:00Z".parse().expect("a date");
        assert_eq!(message.arrival.at, Some(arrived));
    }
}
