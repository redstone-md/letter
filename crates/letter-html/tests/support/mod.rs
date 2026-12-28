//! A page as the window opens it.

#![allow(dead_code, reason = "each test uses what it needs")]

use futures::{StreamExt, channel::mpsc::UnboundedReceiver};
use letter_html::{Look, Page, PageColors, PageEngine, PageEvent, PageSource};

pub fn look(width: f32) -> Look {
    Look {
        width,
        scale: 1.,
        font_family: "sans-serif".into(),
        font_size: 14.,
        colors: PageColors {
            background: 0x112233,
            text: 0xffffff,
            link: 0x88aaff,
            pen: 0x6b5410,
            pen_active: 0x7f620b,
        },
    }
}

pub fn open(markup: &str) -> (Page, UnboundedReceiver<PageEvent>) {
    let source = PageSource {
        markup: markup.to_owned(),
        images: Vec::new(),
        loader: None,
        hides_quotes: true,
    };
    let (page, events) = Page::open(source, &PageEngine::new(Vec::new())).expect("a thread");
    page.set_look(look(600.));
    page.show(0..1);
    (page, events)
}

pub async fn next(events: &mut UnboundedReceiver<PageEvent>) -> PageEvent {
    events.next().await.expect("the page is open")
}
