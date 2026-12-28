//! Pictures that travel inside a message.

use std::{borrow::Cow, collections::HashMap};

use lettre::message::{Attachment, SinglePart, header::ContentType};

use super::html::Fragment;
use crate::{
    domain::message::InlineImage,
    infrastructure::parsing::html::{embedded, embedded_addresses},
};

const LONGEST_ID: usize = 200;

/// The pictures of one message, each under a name of its own. Two pages that
/// come together in one message may use the same name for different pictures.
#[derive(Default)]
pub(super) struct Pictures<'d> {
    all: Vec<(String, &'d [u8])>,
}

impl<'d> Pictures<'d> {
    /// Takes the pictures that the page shows and makes it point to them.
    pub fn adopt(&mut self, page: Fragment, images: &'d [InlineImage]) -> Fragment {
        if images.is_empty() {
            return page;
        }
        let mut shown = embedded(&page.markup);
        shown.extend(embedded(&page.styles));
        let mut renamed = HashMap::new();
        for image in images {
            // The first of two pictures with one name is shown.
            if !shown.remove(&image.content_id) {
                continue;
            }
            let name = self.add(image);
            if name != image.content_id {
                renamed.insert(image.content_id.clone(), name);
            }
        }
        if renamed.is_empty() {
            return page;
        }
        Fragment {
            styles: pointed(&page.styles, &renamed).into_owned(),
            markup: pointed(&page.markup, &renamed).into_owned(),
        }
    }

    /// Returns the name under which the picture travels.
    fn add(&mut self, image: &'d InlineImage) -> String {
        let id = &image.content_id;
        let known = self.all.iter().find(|(name, _)| name == id);
        match known {
            Some((_, data)) if *data == image.data => return id.clone(),
            None if is_plain(id) => {
                self.all.push((id.clone(), &image.data));
                return id.clone();
            }
            _ => {}
        }
        let mut number = self.all.len() + 1;
        let name = loop {
            let name = format!("picture-{number}@letter");
            if self.all.iter().all(|(taken, _)| *taken != name) {
                break name;
            }
            number += 1;
        };
        self.all.push((name.clone(), &image.data));
        name
    }

    pub fn into_parts(self) -> Vec<SinglePart> {
        self.all
            .into_iter()
            .enumerate()
            .map(|(index, (id, data))| {
                let (kind, ending) = kind_of(&id, data);
                let name = format!("picture-{}.{ending}", index + 1);
                Attachment::new_inline_with_name(id, name).body(data.to_vec(), kind)
            })
            .collect()
    }
}

/// Whether the name can stand in a header and in an address as it is.
fn is_plain(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= LONGEST_ID
        && id
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !b"<>()\"'\\%&".contains(&byte))
}

/// The page with every `cid:` address of a renamed picture changed.
fn pointed<'p>(page: &'p str, renamed: &HashMap<String, String>) -> Cow<'p, str> {
    let mut result = String::new();
    let mut written = 0;
    for (start, address) in embedded_addresses(page) {
        if let Some(name) = renamed.get(&address.replace("%40", "@")) {
            result.push_str(&page[written..start]);
            result.push_str(name);
            written = start + address.len();
        }
    }
    if written == 0 {
        return Cow::Borrowed(page);
    }
    result.push_str(&page[written..]);
    Cow::Owned(result)
}

/// The kind of a picture by its first bytes, because drafts do not keep it, and
/// the ending of its name.
fn kind_of(id: &str, data: &[u8]) -> (ContentType, &'static str) {
    let is_web = data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP");
    let is_drawing = || {
        let start = String::from_utf8_lossy(&data[..data.len().min(1000)]);
        start
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
            && start.contains("<svg")
    };
    let by_content = match data {
        [0x89, b'P', b'N', b'G', ..] => Some(("image/png", "png")),
        [0xff, 0xd8, 0xff, ..] => Some(("image/jpeg", "jpg")),
        [b'G', b'I', b'F', b'8', ..] => Some(("image/gif", "gif")),
        [b'B', b'M', ..] => Some(("image/bmp", "bmp")),
        _ if is_web => Some(("image/webp", "webp")),
        _ if is_drawing() => Some(("image/svg+xml", "svg")),
        _ => None,
    };
    let (kind, ending) = by_content.unwrap_or_else(|| by_name(id));
    // Every kind here is well formed, so the second one is never needed.
    let kind = ContentType::parse(kind).unwrap_or(ContentType::TEXT_PLAIN);
    (kind, ending)
}

/// Outlook calls its pictures `image001.png@01DC…`.
fn by_name(id: &str) -> (&'static str, &'static str) {
    let name = id.split('@').next().unwrap_or_default();
    mime_guess::from_path(name)
        .first_raw()
        .filter(|kind| kind.starts_with("image/"))
        .map_or(("application/octet-stream", "bin"), |kind| (kind, "img"))
}
