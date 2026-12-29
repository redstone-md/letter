//! The text of a message: what the user wrote, the signature, the original.

use lettre::message::{MultiPart, SinglePart};

use super::{html::Fragment, original, pictures::Pictures};
use crate::domain::{
    draft::{Draft, Original},
    message::HtmlBody,
};

pub(super) enum Text {
    Plain(SinglePart),
    /// The plain version beside the design with its pictures.
    Designed(MultiPart),
}

impl Text {
    pub fn of(draft: &Draft, signature: &str) -> Self {
        let plain = SinglePart::plain(plain(draft, signature));
        match Page::of(draft, signature) {
            Some(page) => Self::Designed(page.beside(plain)),
            None => Self::Plain(plain),
        }
    }
}

fn plain(draft: &Draft, signature: &str) -> String {
    let signature = (!signature.is_empty()).then(|| format!("-- \n{signature}"));
    let blocks = [
        Some(draft.body.clone()),
        signature,
        draft.original.as_ref().and_then(original::plain),
    ];
    let blocks: Vec<String> = blocks
        .into_iter()
        .flatten()
        .filter(|block| !block.is_empty())
        .collect();
    blocks.join("\n\n")
}

/// The version with formatting.
#[derive(Default)]
struct Page<'d> {
    styles: String,
    markup: String,
    pictures: Pictures<'d>,
}

impl<'d> Page<'d> {
    /// `None` when nothing in the draft has a design.
    fn of(draft: &'d Draft, signature: &str) -> Option<Self> {
        let written = designed(draft.html.as_ref());
        let text = match &draft.original {
            Some(Original::Quoted(text) | Original::Forwarded(text)) => Some(text),
            Some(Original::Attached(_)) | None => None,
        };
        let earlier = text.and_then(|text| designed(text.html.as_ref()));
        if written.is_none() && earlier.is_none() {
            return None;
        }
        let mut page = Self::default();
        let body = page_or_text(written, &draft.body, Fragment::of_page);
        page.add("<div>", body, written, "</div>");
        if !signature.is_empty() {
            let signature = Fragment::of_text(&format!("-- \n{signature}"));
            page.add("<br><div class=\"signature\">", signature, None, "</div>");
        }
        if let (Some(original), Some(text)) = (&draft.original, text) {
            let frame = original::frame(original);
            page.add(frame.above, Fragment::of_text(&text.intro), None, "");
            let earlier_text = page_or_text(earlier, text.text.trim_end(), Fragment::of_original);
            page.add(frame.between, earlier_text, earlier, frame.below);
        }
        Some(page)
    }

    fn add(&mut self, before: &str, part: Fragment, html: Option<&'d HtmlBody>, after: &str) {
        let images = html.map_or(&[][..], |html| &html.images);
        let part = self.pictures.adopt(part, images);
        self.styles.push_str(&part.styles);
        for piece in [before, &part.markup, after] {
            self.markup.push_str(piece);
        }
        self.markup.push('\n');
    }

    fn beside(self, plain: SinglePart) -> MultiPart {
        let html = SinglePart::html(format!(
            "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n{}</head>\n<body>\n{}</body>\n</html>\n",
            self.styles, self.markup
        ));
        let versions = MultiPart::alternative().singlepart(plain);
        let pictures = self.pictures.into_parts();
        if pictures.is_empty() {
            return versions.singlepart(html);
        }
        let design = pictures
            .into_iter()
            .fold(MultiPart::related().singlepart(html), MultiPart::singlepart);
        versions.multipart(design)
    }
}

fn designed(html: Option<&HtmlBody>) -> Option<&HtmlBody> {
    html.filter(|html| !html.markup.trim().is_empty())
}

fn page_or_text(html: Option<&HtmlBody>, text: &str, read: fn(&str) -> Fragment) -> Fragment {
    html.map_or_else(|| Fragment::of_text(text), |html| read(&html.markup))
}
