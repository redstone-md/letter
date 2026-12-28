//! Lines below the text of a case: where its links lead, and what is known of
//! those addresses; how earlier cases of the kind ended.

use std::collections::HashSet;

use gpui::{AnyElement, App, Context, Div, Task, div, prelude::*, px};
use letter_attention::Party;
use letter_core::MessageContent;
use letter_mail::MessageId;
use rust_i18n::t;

use super::{
    Reader,
    dossier::{CaseFile, Seen, Trust, registered_domain},
    link_card::{Destination, domain_label},
    passage::Passage,
};
use crate::{
    app::triage::Fault,
    shared::{
        due::span,
        palette::Palette,
        plural::plural,
        ui::{IconName, dp, focus_ring, icon},
    },
};

/// More addresses than this would hide the ones that matter.
const MOST_LINKS: usize = 3;

/// An address in the newest mail of a case.
#[derive(Debug, Clone)]
pub struct KnownLink {
    message: MessageId,
    target: String,
    seen: Seen,
}

impl Reader {
    /// Looks the addresses up in earlier mail. It may take a while, so the
    /// card does not wait for it.
    pub(super) fn look_up_links(&self, cx: &mut Context<Self>) -> Task<()> {
        let case = self
            .dossier
            .as_ref()
            .and_then(|dossier| dossier.case.as_ref());
        let newest = case.and_then(|file| file.letters.iter().find(|(_, it)| !it.is_outgoing));
        let Some((message, letter)) = newest.filter(|(_, it)| it.trust() == Trust::Confirmed)
        else {
            return Task::ready(());
        };
        let Some(party) = letter
            .facts
            .as_ref()
            .map(|facts| facts.sender.party.clone())
        else {
            return Task::ready(());
        };
        let content = letter.content.clone();
        let (message, reader) = (*message, self.dossier_reader(cx));
        let looking = cx.background_spawn(async move {
            let links = own_links(&content);
            let mut known = Vec::new();
            for (target, domain) in links {
                let seen = reader.seen(&party, &domain, message)?;
                // Nobody wonders that a sender links to itself, or that a
                // person sends a new address.
                let is_expected = match &party {
                    Party::Organisation(id) => id.as_str() == domain,
                    Party::Person(_) => true,
                };
                if matches!(seen, Seen::Since(_)) || seen == Seen::Never && !is_expected {
                    known.push(KnownLink {
                        message,
                        target,
                        seen,
                    });
                }
            }
            Ok::<_, Fault>(known)
        });
        cx.spawn(async move |this, cx| {
            let links = looking.await.unwrap_or_else(|error| {
                tracing::warn!(%error, "links are shown without their history");
                Vec::new()
            });
            this.update(cx, |this, cx| {
                this.links = links;
                cx.notify();
            })
            .ok();
        })
    }

    /// The lines that belong below a message.
    pub(super) fn link_rows(&self, message: MessageId, cx: &Context<Self>) -> Vec<AnyElement> {
        let links = self.links.iter().filter(|link| link.message == message);
        let links = links
            .enumerate()
            .map(|(index, link)| Self::link_row(index, link, cx));
        links.collect()
    }

    fn link_row(index: usize, link: &KnownLink, cx: &Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let known = match &link.seen {
            Seen::Since(year) => t!("link.known_since", year = year),
            _ => t!("link.is_new"),
        };
        let (message, to) = (link.message, Destination::link(&link.target, None));
        let address = div()
            .id(("known-link", index))
            .role(gpui::Role::Link)
            .aria_label(link.target.clone())
            .rounded(px(4.))
            .text_color(palette.accent)
            .cursor_pointer()
            .tab_index(0)
            .hover(gpui::Styled::underline)
            .focus_visible(|style| style.shadow(focus_ring(palette.accent, palette.surface)))
            .on_click(cx.listener(move |this, _, _, cx| this.follow(message, to.clone(), cx)))
            .child(domain_label(&link.target));
        line(IconName::Link, cx)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .child(div().pr(dp(4.)).child(t!("link.leads_to").into_owned()))
                    .child(address)
                    .child(format!(", {known}")),
            )
            .into_any_element()
    }
}

/// Addresses the sender wrote, not those in a complaint or a quote, one for
/// each domain.
fn own_links(content: &MessageContent) -> Vec<(String, String)> {
    let written = content.alternatives.iter().flat_map(|part| {
        let passages = Passage::all_of(part).into_iter();
        let own: Vec<_> = passages.filter(|passage| !passage.folds()).collect();
        part.links.iter().filter(move |link| {
            let has_label =
                |passage: &Passage| part.text[passage.range.clone()].contains(&link.label);
            link.target.starts_with("http") && own.iter().any(has_label)
        })
    });
    let mut known = HashSet::new();
    written
        .filter_map(|link| Some((link.target.clone(), registered_domain(&link.target)?)))
        .filter(|(_, domain)| known.insert(domain.clone()))
        .take(MOST_LINKS)
        .collect()
}

/// How earlier cases about the same thing went.
pub fn earlier_row(file: &CaseFile, cx: &App) -> Option<Div> {
    let earlier = file.earlier.as_ref()?;
    let who = || file.case.content.who.clone();
    let words = t!(
        "card.earlier",
        about = earlier.object.clone().unwrap_or_else(who),
        cases = plural("card.cases", earlier.count as u64),
        time = span(earlier.last_took)
    );
    let words = div().flex_1().min_w_0().child(words.into_owned());
    Some(line(IconName::History, cx).child(words))
}

fn line(symbol: IconName, cx: &App) -> Div {
    let palette = Palette::of(cx);
    div()
        .min_h(dp(28.))
        .py(dp(4.))
        .flex()
        .gap(dp(8.))
        .text_color(palette.muted)
        .child(div().pt(dp(2.)).child(icon(symbol, dp(16.), palette.muted)))
}

#[cfg(test)]
mod tests {
    use letter_core::{Alternative, AlternativeKind, Link, Section, SectionKind};

    use super::*;

    #[test]
    fn addresses_of_a_complaint_are_not_those_of_the_sender() {
        let mut part = Alternative::whole(AlternativeKind::Plain, "a.test/1 a.test/2\n> b.test/3");
        let link = |label: &str| Link {
            target: format!("https://{label}"),
            label: label.to_owned(),
        };
        part.links = ["a.test/1", "a.test/2", "b.test/3"].map(link).to_vec();
        let section = |kind, start, end| Section { kind, start, end };
        part.sections = vec![
            section(SectionKind::Newest, 0, 18),
            section(SectionKind::Quoted, 18, 28),
        ];
        let content = MessageContent {
            alternatives: vec![part],
            ..MessageContent::default()
        };

        let links = own_links(&content);

        let expected = ("https://a.test/1".to_owned(), "a.test".to_owned());
        assert_eq!(links, [expected]);
    }
}
