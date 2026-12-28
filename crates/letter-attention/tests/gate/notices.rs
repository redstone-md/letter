//! The invented notices of the prototype.

use letter_core::{Alternative, AlternativeKind, Link};

use crate::world::{Mail, plain};

pub const FILTERED: &str =
    " Traffic is now filtered and legitimate visitors are not affected by it.";
pub const NO_ACTION: &str = "No action is needed on your side.";

/// "We have just detected an attack", with everything that may change.
#[derive(Clone)]
pub struct Notice {
    pub ip: &'static str,
    pub host: &'static str,
    pub reference: &'static str,
    pub day: &'static str,
    pub path: &'static str,
    pub hours: &'static str,
    /// The column at which the lines are wrapped.
    pub width: usize,
    pub has_reference: bool,
}

impl Default for Notice {
    fn default() -> Self {
        Self {
            ip: "192.0.2.1",
            host: "web-1.example.net",
            reference: "AB12345",
            day: "28 Dec",
            path: "ev/1",
            hours: "26",
            width: 72,
            has_reference: true,
        }
    }
}

impl Notice {
    pub fn subject(&self) -> String {
        format!("Attack detected on {}", self.ip)
    }

    pub fn text(&self) -> String {
        let reference = format!("Reference {}, {}.", self.reference, self.day);
        let paragraphs = [
            "Dear Alex,".to_owned(),
            format!(
                "We have just detected an attack on IP address {} ({}).{FILTERED}",
                self.ip, self.host
            ),
            format!(
                "Filtering stays active for {} hours after the end of the attack.",
                self.hours
            ),
            format!(
                "You can follow the event here: https://panel.hostnord.example/{}",
                self.path
            ),
            NO_ACTION.to_owned(),
            reference.clone(),
            "Customer support Mon-Fri 8:00-20:00.".to_owned(),
        ];
        let kept = paragraphs
            .iter()
            .filter(|paragraph| self.has_reference || **paragraph != reference);
        let wrapped: Vec<_> = kept.map(|it| wrap(it, self.width)).collect();
        wrapped.join("\n\n")
    }

    pub fn mail(&self, at: i64) -> Mail {
        Mail::new(at, &self.subject(), vec![with_links(plain(&self.text()))])
    }

    /// Both versions, the page with its logo.
    pub fn both(&self, at: i64) -> Mail {
        let text = Self {
            width: usize::MAX,
            ..self.clone()
        }
        .text();
        let versions = vec![with_links(plain(&text)), page(&self.subject(), &text)];
        Mail::new(at, &self.subject(), versions)
    }
}

pub fn end(at: i64) -> Mail {
    Mail::plain(
        at,
        "End of the attack on 192.0.2.1",
        "The situation on 192.0.2.1 is back to normal.\n\nCustomer support Mon-Fri 8:00-20:00.",
    )
}

/// What the parser makes of a page with a logo, a heading and paragraphs.
pub fn page(heading: &str, text: &str) -> Alternative {
    let whole = format!("{heading}\n\n{text}");
    let mut part = with_links(Alternative::whole(AlternativeKind::Html, whole));
    part.pictures = vec!["https://cdn.hostnord.example/logo.png".into()];
    part
}

/// The parser finds the addresses that stand in the text.
pub fn with_links(mut part: Alternative) -> Alternative {
    let words = part.text.split_whitespace();
    let targets = words.filter(|word| word.starts_with("https://"));
    part.links = targets
        .map(|target| Link {
            target: target.to_owned(),
            label: target.to_owned(),
        })
        .collect();
    part
}

fn wrap(paragraph: &str, width: usize) -> String {
    let mut lines = vec![String::new()];
    for word in paragraph.split(' ') {
        let line = lines.last_mut().expect("a line");
        if line.is_empty() {
            line.push_str(word);
        } else if line.len() + 1 + word.len() <= width {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_owned());
        }
    }
    lines.join("\n")
}
