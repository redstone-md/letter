//! A card in the language of Windows notifications.

use rust_i18n::t;

use super::toast::Card;

/// The document that Windows shows.
pub(super) fn toast_xml(card: &Card) -> String {
    let (attributes, audio) = match (card.is_silent, card.until) {
        (true, _) => ("", r#"<audio silent="true"/>"#),
        // It stays for 25 seconds and then lies in the notification centre.
        // Unlike a reminder it obeys the focus mode of Windows.
        (false, Some(_)) => (
            r#" duration="long""#,
            r#"<audio src="ms-winsoundevent:Notification.Mail"/>"#,
        ),
        // It stays on the screen until the user does something.
        (false, None) => (
            r#" scenario="reminder""#,
            r#"<audio src="ms-winsoundevent:Notification.Reminder"/>"#,
        ),
    };
    let open = t!("alert.open");
    let buttons = card
        .buttons
        .iter()
        .map(|(name, label)| (*name, label.as_str()))
        // A code is copied more often than its mail is opened.
        .chain([("open", &*open)]);
    let buttons: String = buttons
        .map(|(name, label)| {
            let label = escaped(label);
            format!(r#"<action content="{label}" arguments="{name}"/>"#)
        })
        .collect();
    let (title, body) = (escaped(&card.title), escaped(&card.body));
    format!(
        r#"<toast launch="open"{attributes}><visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual><actions>{buttons}</actions>{audio}</toast>"#
    )
}

/// A sender writes what he likes, and XML refuses most control characters.
fn escaped(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&apos;"),
            '\n' | '\t' => safe.push(sign),
            '\u{fffe}' | '\u{ffff}' => {}
            _ if sign.is_control() => {}
            _ => safe.push(sign),
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::presence::toast::COPY;

    #[test]
    fn a_sender_writes_no_xml_and_a_code_is_no_reminder() {
        let mut card = Card {
            tag: "alert/1".into(),
            title: "</text><action content=\"x\"/>\u{0}".into(),
            body: "a & b".into(),
            buttons: vec![(COPY, "Copy 482 913".into())],
            is_silent: false,
            until: None,
        };
        let xml = toast_xml(&card);
        assert!(xml.contains("&lt;/text&gt;&lt;action content=&quot;x&quot;/&gt;</text>"));
        assert!(xml.contains("a &amp; b") && !xml.contains('\u{0}'));
        assert!(xml.contains(r#"<action content="Copy 482 913" arguments="copy"/>"#));
        assert!(xml.contains("scenario=\"reminder\""));

        card.until = Some(chrono::Utc::now());
        assert!(!toast_xml(&card).contains("scenario"));
    }
}
