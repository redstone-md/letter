use std::{
    collections::HashMap,
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
};

use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};
use data_url::DataUrl;
use image::ImageReader;
use url::Url;

use crate::{limits, worker::Command};

/// A small file can unpack into gigabytes.
const LARGEST_PICTURE: u64 = 25_000_000;

/// Takes a picture, or nothing if it is unavailable. May run on any thread.
pub type PictureHandler = Box<dyn FnOnce(Option<Bytes>) + Send>;

/// Fetches pictures from the internet once the user allowed it.
pub trait PictureLoader: Send + Sync + 'static {
    fn load(&self, url: Url, done: PictureHandler);
}

/// Decides what a page may read: its own parts always, the network only
/// through a loader, and never local files.
pub(crate) struct PageResources {
    pub images: HashMap<String, Bytes>,
    pub loader: Option<Arc<dyn PictureLoader>>,
    pub blocked: Arc<AtomicUsize>,
    /// Grows with every style that is read.
    pub sibling_rules: Arc<AtomicUsize>,
    pub commands: Sender<Command>,
}

impl PageResources {
    fn own_part(&self, url: &Url) -> Option<Bytes> {
        match url.scheme() {
            "data" => {
                let (body, _) = DataUrl::process(url.as_str()).ok()?.decode_to_vec().ok()?;
                Some(body.into())
            }
            "cid" => {
                let id = url.path();
                let plain = id.replace("%40", "@");
                self.images.get(id).or(self.images.get(&plain)).cloned()
            }
            _ => None,
        }
    }
}

impl NetProvider for PageResources {
    fn fetch(&self, _page: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url = request.url;
        let is_remote = matches!(url.scheme(), "http" | "https");
        match &self.loader {
            Some(loader) if is_remote => {
                let commands = self.commands.clone();
                let rules = self.sibling_rules.clone();
                let address = url.to_string();
                let done = move |bytes| {
                    finish(handler, address, bytes, &rules);
                    // The page may be closed by now.
                    commands.send(Command::Refresh).ok();
                };
                loader.load(url, Box::new(done));
            }
            _ => {
                if is_remote {
                    self.blocked.fetch_add(1, Ordering::Relaxed);
                }
                let part = self.own_part(&url);
                finish(handler, url.to_string(), part, &self.sibling_rules);
            }
        }
    }
}

fn finish(
    handler: Box<dyn NetHandler>,
    url: String,
    bytes: Option<Bytes>,
    sibling_rules: &AtomicUsize,
) {
    // Without an answer the page would wait for its stylesheets forever.
    let Some(bytes) = bytes else {
        return handler.error(url, "not available".into());
    };
    match picture_size(&bytes) {
        Some(size) if size > LARGEST_PICTURE => handler.error(url, "too large".into()),
        Some(_) => handler.bytes(url, bytes),
        // Anything else is a stylesheet or a font.
        None => {
            if let Ok(style) = std::str::from_utf8(&bytes) {
                sibling_rules.fetch_add(limits::sibling_rules(style), Ordering::AcqRel);
            }
            handler.bytes(url, bytes);
        }
    }
}

fn picture_size(bytes: &Bytes) -> Option<u64> {
    let reader = ImageReader::new(Cursor::new(bytes));
    let (width, height) = reader.with_guessed_format().ok()?.into_dimensions().ok()?;
    Some(u64::from(width) * u64::from(height))
}
