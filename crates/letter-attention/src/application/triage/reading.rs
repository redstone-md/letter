//! The facts that need neither words nor a check of the sender.

use std::net::{IpAddr, Ipv6Addr};

use letter_core::{Attachment, Gap, MessageContent, Protection, SectionKind, TraceLine};

use crate::model::{
    evidence::{Evidence, Receiver},
    facts::TextFacts,
    finding::What,
};

/// With less own text than this, a document is the message.
const SHORT_TEXT: usize = 200;

/// The names under which others address the user.
pub(super) fn own_names(evidence: &Evidence) -> Vec<&str> {
    evidence
        .content
        .recipients()
        .filter(|address| is_mine(&evidence.receiver, &address.email))
        .map(|address| address.name.as_str())
        .collect()
}

/// Named in To, Cc or by the delivering server. Mail that names nobody of the
/// user (Bcc, a list alias) counts too, unless it went to many people.
pub(super) fn is_addressed_to_me(evidence: &Evidence) -> bool {
    let content = &evidence.content;
    let is_named = content
        .recipients()
        .map(|address| address.email.as_str())
        .any(|email| is_mine(&evidence.receiver, email));
    is_named || !content.is_bulk()
}

/// Everything Letter did not read, and a document that carries the message
/// itself.
pub(super) fn gaps(evidence: &Evidence, words: &TextFacts) -> Vec<Gap> {
    let content = &evidence.content;
    let mut gaps = content.gaps.clone();
    if content.protection == Protection::Encrypted && !gaps.contains(&Gap::Encrypted) {
        gaps.push(Gap::Encrypted);
    }
    let points_to_file = words
        .findings
        .iter()
        .any(|finding| finding.what == What::SeeFile);
    if points_to_file || own_text(content) < SHORT_TEXT {
        let files = content.attachments.iter().filter(|file| is_document(file));
        for file in files {
            let gap = Gap::File(file.name.clone());
            if !gaps.contains(&gap) {
                gaps.push(gap);
            }
        }
    }
    gaps
}

/// The address the message came from, as the first server saw it that took it
/// from the open network. Hops inside the provider have private addresses or
/// none.
pub(super) fn last_hop(content: &MessageContent) -> Option<IpAddr> {
    content.trace.iter().find_map(|line| match line {
        TraceLine::Received(hop) => hop.address.filter(|address| is_public(*address)),
        _ => None,
    })
}

pub(super) fn written_to(evidence: &Evidence) -> Vec<String> {
    let mut written_to: Vec<String> = evidence
        .content
        .recipients()
        .map(|address| address.email.to_lowercase())
        .filter(|email| !is_mine(&evidence.receiver, email))
        .collect();
    written_to.sort();
    written_to.dedup();
    written_to
}

fn is_mine(receiver: &Receiver, email: &str) -> bool {
    receiver.own_addresses.iter().any(|own| own.matches(email))
}

/// Characters the sender wrote now, in the longest version of the text.
fn own_text(content: &MessageContent) -> usize {
    content
        .alternatives
        .iter()
        .map(|part| {
            part.pieces(SectionKind::Newest)
                .map(|(_, text)| text.trim().chars().count())
                .sum()
        })
        .max()
        .unwrap_or(0)
}

fn is_document(file: &Attachment) -> bool {
    let kind = file.media_type.as_str();
    let is_decoration = ["image/", "audio/", "video/", "text/calendar", "text/vcard"]
        .iter()
        .any(|start| kind.starts_with(start));
    let is_calendar = kind == "application/ics" || file.name.to_lowercase().ends_with(".ics");
    !is_decoration && !is_calendar && !file.is_signature()
}

fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            !(address.is_private() || address.is_loopback() || address.is_link_local())
        }
        IpAddr::V6(address) => match address.to_ipv4_mapped() {
            Some(address) => is_public(IpAddr::V4(address)),
            None => !is_local(address),
        },
    }
}

fn is_local(address: Ipv6Addr) -> bool {
    address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local()
}
