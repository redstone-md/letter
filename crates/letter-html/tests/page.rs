//! Pages through the public API: what they draw, fetch and answer.

use std::sync::{Arc, Mutex};

use futures::{StreamExt, channel::mpsc::UnboundedReceiver, executor::block_on};
use letter_html::{
    Look, Page, PageColors, PageEngine, PageEvent, PageSource, PictureHandler, PictureLoader,
    Pointer, Tile,
};
use url::Url;

/// Remembers what was asked for and answers that it is unavailable.
#[derive(Default)]
struct Recorder(Mutex<Vec<String>>);

impl PictureLoader for Recorder {
    fn load(&self, url: Url, done: PictureHandler) {
        self.0.lock().expect("no panic").push(url.into());
        done(None);
    }
}

fn open(
    markup: &str,
    loader: Option<Arc<dyn PictureLoader>>,
) -> (Page, UnboundedReceiver<PageEvent>) {
    let source = PageSource {
        markup: markup.into(),
        images: Vec::new(),
        loader,
        hides_quotes: true,
    };
    let (page, events) = Page::open(source, &PageEngine::new(Vec::new())).expect("a thread");
    page.set_look(Look {
        width: 600.,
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
    });
    page.show(0..1);
    (page, events)
}

fn first_tile(events: &mut UnboundedReceiver<PageEvent>) -> Tile {
    block_on(async {
        loop {
            match events.next().await.expect("the page is open") {
                PageEvent::Tile(tile) => return tile,
                PageEvent::Failed => panic!("the page failed"),
                _ => {}
            }
        }
    })
}

fn pixel(tile: &Tile, x: usize, y: usize) -> &[u8] {
    let start = (y * tile.width as usize + x) * 4;
    &tile.pixels[start..start + 4]
}

const TRACKED: &str = "<link rel=stylesheet href='https://ads.example/a.css'>
    <iframe src='https://ads.example/frame'></iframe><img src='file:///etc/passwd'>
    <img src='https://ads.example/open.gif'><p>Hello</p>";

#[test]
fn nothing_is_fetched_without_a_loader() {
    let (_page, mut events) = open(TRACKED, None);

    let layout = block_on(events.next());

    assert!(matches!(layout, Some(PageEvent::Layout { blocked: 2, .. })));
}

#[test]
fn a_loader_is_asked_for_pictures_and_styles_only() {
    let recorder = Arc::new(Recorder::default());
    let (_page, mut events) = open(TRACKED, Some(recorder.clone()));

    first_tile(&mut events);

    let mut asked = recorder.0.lock().expect("no panic").clone();
    asked.sort();
    assert_eq!(
        asked,
        ["https://ads.example/a.css", "https://ads.example/open.gif"]
    );
}

#[test]
fn a_page_as_high_as_its_window_is_not_cut_off() {
    let (_page, mut events) = open(
        "<html style='height:100%'><body style='margin:0;height:100%;overflow:hidden'>
         <div style='height:100%;overflow:auto'>
         <p style='margin:0;height:40px;background:#ff0000'>Server locked</p></div>",
        None,
    );

    assert_eq!(pixel(&first_tile(&mut events), 300, 30), [0, 0, 0xff, 0xff]);
}

#[test]
fn plain_letters_take_the_theme_and_designs_get_paper() {
    let (_plain, mut plain_events) = open("<p>Hello</p>", None);
    let (_design, mut design_events) = open(
        "<body style='margin:0'><div style='background:#ff0000;height:40px'></div><p>Hi</p>",
        None,
    );

    let plain = first_tile(&mut plain_events);
    let design = first_tile(&mut design_events);

    assert_eq!(pixel(&plain, 599, 2), [0x33, 0x22, 0x11, 0xff]);
    assert_eq!(pixel(&design, 300, 20), [0, 0, 0xff, 0xff]);
    assert_eq!(pixel(&design, 599, 60), [0xff, 0xff, 0xff, 0xff]);
}

#[test]
fn links_open_only_web_and_mail_addresses() {
    let (page, mut events) = open(
        "<body style='margin:0;color:black'>
         <a href='javascript:alert(1)' style='display:block;height:50px'>a</a>
         <a href='https://example.com/x' style='display:block;height:50px'>b</a>",
        None,
    );
    first_tile(&mut events);

    for y in [25., 75.] {
        page.point(Pointer::Down(10., y));
        page.point(Pointer::Up(10., y));
    }

    let opened = block_on(async {
        loop {
            if let Some(PageEvent::Open(link)) = events.next().await {
                return link;
            }
        }
    });
    assert_eq!(opened, "https://example.com/x");
}

#[test]
fn selected_text_is_copied_without_the_hidden_quote() {
    let (page, mut events) = open(
        "<p>See you on Friday</p><div class=gmail_quote>Earlier message</div>",
        None,
    );
    first_tile(&mut events);

    page.point(Pointer::Down(1., 24.));
    page.point(Pointer::Drag(590., 24.));
    page.copy();

    let copied = block_on(async {
        loop {
            if let Some(PageEvent::Copied(text)) = events.next().await {
                return text;
            }
        }
    });
    assert_eq!(copied, "See you on Friday");
}

#[test]
fn absurd_nesting_fails_the_page_and_not_the_program() {
    for depth in [600, 100_000] {
        let (_page, mut events) = open(&"<div>".repeat(depth), None);

        let answer = block_on(events.next());

        assert!(matches!(answer, Some(PageEvent::Failed)), "{depth}");
    }
}

#[test]
fn deep_but_real_nesting_is_drawn() {
    let markup = "<table><tr><td>".repeat(110) + "Deep";
    let (_page, mut events) = open(&markup, None);

    first_tile(&mut events);
}

/// `<p>a</p>` eight thousand times is 64 KB of mail and once took a minute.
#[test]
fn many_siblings_do_not_keep_a_core_busy() {
    let begun = std::time::Instant::now();
    let long = "<p>a</p>".repeat(8000);
    let (_page, mut events) = open(&long, None);
    first_tile(&mut events);

    for selector in [
        "i ~ p",
        "p:nth-child(2n)",
        "p:last-of-type",
        "p:\\6eth-child(2n)",
    ] {
        let markup = format!("<style>{selector}{{color:red}}</style>{long}");
        let (_page, mut events) = open(&markup, None);
        let answer = block_on(events.next());
        assert!(matches!(answer, Some(PageEvent::Failed)), "{selector}");
    }

    let rows = "<tr class=\"a b\"><td>1".repeat(1000);
    let table = format!("<style>tr:nth-child(2n), a[rel~=b]{{color:red}}</style><table>{rows}");
    let (_page, mut events) = open(&table, None);
    first_tile(&mut events);
    assert!(begun.elapsed().as_secs() < 10, "{:?}", begun.elapsed());
}

#[test]
fn what_follows_the_start_of_a_quote_is_hidden() {
    let (_page, mut events) = open(
        "<body style='margin:0'><div id=appendonsend></div>Old<hr><div><div id=divRplyFwdMsg>
         From</div><p style='background:#ff0000;height:40px'>Old</p></div>
         <p style='background:#ff0000;height:40px'>Old</p>",
        None,
    );
    let Some(PageEvent::Layout { height, .. }) = block_on(events.next()) else {
        panic!("no layout");
    };
    assert!(height < 40., "{height}");
}
