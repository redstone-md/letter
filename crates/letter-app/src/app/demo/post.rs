//! Writes mail as a server would have stored it, so that the demo takes the
//! same way as real mail: bytes, parser, rules, place.

use chrono::{DateTime, Utc};
use letter_accounts::Account;
use letter_mail::{Address, Draft, HtmlBody, MailError, MimeComposer};

use super::files;

/// The server of every demo account. Its results are believed.
pub(super) const SERVER: &str = "mx.letter-demo.example";

/// The headers that surround a text.
pub(super) struct Envelope<'a> {
    /// Message-ID without its domain; the same in every language.
    pub name: &'a str,
    pub from: Address,
    pub to: &'a str,
    pub subject: &'a str,
    pub at: DateTime<Utc>,
    pub answers: Option<&'a str>,
    /// `None` for mail the owner sent, which no server checked.
    pub is_proven: Option<bool>,
    pub is_newsletter: bool,
}

impl Envelope<'_> {
    pub fn plain(&self, text: &str) -> Vec<u8> {
        self.with(&format!("{TEXT}\r\n\r\n{text}\r\n"), &[])
    }

    pub fn designed(&self, text: &str, design: &HtmlBody) -> Vec<u8> {
        let html = &design.markup;
        self.with(
            &format!(
                "MIME-Version: 1.0\r\n\
                 Content-Type: multipart/alternative; boundary=letter-demo\r\n\r\n\
                 --letter-demo\r\n{TEXT}\r\n\r\n{text}\r\n\
                 --letter-demo\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{html}\r\n\
                 --letter-demo--\r\n"
            ),
            &[],
        )
    }

    /// The composer knows how files are encoded, so it writes the content; only
    /// its headers about people and time are replaced.
    pub fn with_files(
        &self,
        account: &Account,
        text: &str,
        names: &[&str],
    ) -> Result<Vec<u8>, MailError> {
        let draft = Draft {
            to: vec![Address::new("", self.to)],
            body: text.to_owned(),
            files: files::named(names),
            ..Draft::default()
        };
        let source = MimeComposer.compose(account, &draft)?;
        let end = source
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap_or(source.len());
        let (head, content) = source.split_at(end);
        let head = String::from_utf8_lossy(head);
        let mut kept = String::new();
        let mut is_about_content = false;
        for line in head.lines() {
            if !line.starts_with([' ', '\t']) {
                let name = line.to_ascii_lowercase();
                is_about_content = name.starts_with("content-") || name.starts_with("mime-");
            }
            if is_about_content {
                kept.push_str(line);
                kept.push_str("\r\n");
            }
        }
        Ok(self.with(kept.trim_end(), content))
    }

    pub fn with(&self, rest: &str, content: &[u8]) -> Vec<u8> {
        let date = self.at.to_rfc2822();
        let Address { name, email } = &self.from;
        let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain);
        let mut head = String::new();
        if let Some(is_proven) = self.is_proven {
            let result = if is_proven {
                format!("dkim=pass header.d={domain}")
            } else {
                "dkim=none; spf=softfail".to_owned()
            };
            head += &format!(
                "Received: from out.{domain} (out.{domain} [198.51.100.9])\r\n\
                 \tby {SERVER} with ESMTPS id 4XyZ; {date}\r\n\
                 Authentication-Results: {SERVER}; {result}\r\n"
            );
        }
        if self.is_newsletter {
            head += &format!(
                "List-Id: <news.{domain}>\r\n\
                 List-Unsubscribe: <https://{domain}/unsubscribe>, <mailto:leave@{domain}>\r\n\
                 List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"
            );
        }
        if let Some(parent) = self.answers {
            head += &format!(
                "In-Reply-To: <{parent}@letter-demo.example>\r\n\
                 References: <{parent}@letter-demo.example>\r\n"
            );
        }
        head += &format!(
            "From: \"{name}\" <{email}>\r\nTo: {}\r\n\
             Message-ID: <{}@letter-demo.example>\r\nDate: {date}\r\nSubject: {}\r\n{rest}",
            self.to, self.name, self.subject,
        );
        // Line ends of the texts are those of this repository.
        let mut raw = head
            .replace("\r\n", "\n")
            .replace('\n', "\r\n")
            .into_bytes();
        raw.extend_from_slice(content);
        raw
    }
}

const TEXT: &str = "Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit";
