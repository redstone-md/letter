//! What a screen reader finds beside a painted page.

use std::fmt::Write;

use futures::executor::block_on;
use letter_html::{Outline, OutlineItem, OutlineKind, PageEvent, Pointer};

mod support;

use support::{look, open};

fn outline(markup: &str) -> Outline {
    let (page, _events) = open(markup);
    block_on(page.outline()).expect("a page that can be shown")
}

/// One line for each item, as a person would note them down.
fn notes(outline: &Outline) -> String {
    let mut notes = String::new();
    for OutlineItem { kind, text, .. } in &outline.items {
        let line = match kind {
            OutlineKind::Heading(level) => format!("h{level}: {text}"),
            OutlineKind::Text => format!("text: {text}"),
            OutlineKind::ListEntry => format!("entry: {text}"),
            OutlineKind::Link(address) => format!("link: {text} -> {address}"),
            OutlineKind::Picture => format!("picture: {text}"),
        };
        writeln!(notes, "{line}").expect("a string takes everything");
    }
    notes
}

#[test]
fn a_mail_is_read_in_the_order_in_which_it_stands() {
    let mail = "<h1><img alt='Host Nord' width=80 height=20></h1>
        <table><tr><td><h2>Server <a href='https://nord.example/web-1'>web-1</a> is locked</h2>
        <p>Reply<br>in the <a href='https://panel.nord.example/'>customer
           <b>panel</b></a> or by <a href='mailto:abuse@nord.example'>mail</a>.</p></td></tr></table>
        <ul><li>Address 192.0.2.7</li><li>Ticket 4711</li></ul>
        <p>See <span style='display:inline-block'>the plan</span> below</p>
        <img alt='A plan of the racks' width=300 height=40><img width=300 height=40>
        <a href='https://nord.example/story'><h3>Our story</h3><p>Read more</p></a>";

    assert_eq!(
        notes(&outline(mail)),
        "h1: Host Nord\n\
         h2: Server web-1 is locked\n\
         link: web-1 -> https://nord.example/web-1\n\
         text: Reply in the\n\
         link: customer panel -> https://panel.nord.example/\n\
         text: or by\n\
         link: mail -> mailto:abuse@nord.example\n\
         text: .\n\
         entry: Address 192.0.2.7\n\
         entry: Ticket 4711\n\
         text: See\n\
         text: the plan\n\
         text: below\n\
         picture: A plan of the racks\n\
         picture: \n\
         h3: Our story\n\
         link: Our story Read more -> https://nord.example/story\n"
    );
}

#[test]
fn what_the_sender_hid_is_not_read() {
    let mail = "<div style='display:none'>preview a</div>
        <div style='max-height:0;overflow:hidden'>preview b <img alt='preview c'></div>
        <div style='font-size:1px;line-height:1px'>preview d</div>
        <div style='visibility:hidden'>preview e</div>
        <div style='opacity:0'><p>preview f</p></div>
        <p style='color:transparent'>preview g</p>
        <p style='position:absolute;left:-9999px'>preview h</p>
        <div style='height:30px;overflow:hidden'><p style='margin-top:90px'>preview i</p></div>
        <div>\u{200c}&nbsp;\u{34f}&zwnj;&nbsp;</div>
        <img src='https://ads.example/open.gif' width=1 height=1>
        <div style='overflow:clip;max-height:0'>preview j</div>
        <div style='max-height:1px;overflow:hidden'>preview k</div>
        <div style='transform:scale(0)'>preview l</div>
        <div style='visibility:hidden'>x<b style='visibility:visible'>Hello</b></div>
        <div class=gmail_quote>Earlier message</div>";

    assert_eq!(notes(&outline(mail)), "text: Hello\n");
}

#[test]
fn letters_without_a_colour_of_their_own_are_read_when_they_can_be_seen() {
    let gradient = "background:linear-gradient(red,blue);-webkit-background-clip:text";
    let mail = format!(
        "<h1 style='{gradient};color:transparent'>Server <b>locked</b></h1>
         <p style='color:transparent;-webkit-text-fill-color:red'>Reply today</p>
         <p style='-webkit-text-fill-color:transparent'>preview</p>"
    );

    assert_eq!(
        notes(&outline(&mail)),
        "h1: Server locked\ntext: Reply today\n"
    );
}

#[test]
fn words_beside_a_picture_do_not_take_its_place() {
    let outline = outline("<p>See <img width=100 height=20 alt=plan> below</p>");

    let [see, plan, below] = [0, 1, 2].map(|index| outline.items[index].areas[0]);
    // Pictures stand on whole pixels and words between them.
    assert!(see.x + see.width <= plan.x + 1., "{outline:?}");
    assert!(below.x + 1. >= plan.x + plan.width, "{outline:?}");
    assert_eq!(outline.items[2].areas.len(), 1);
}

#[test]
fn addresses_that_must_not_open_are_no_links() {
    let mail = "<a href='javascript:alert(1)'>one</a> <a href='file:///etc/passwd'>two</a>
        <a name=here>three</a> <a href=' https://pay.example/ '>https://\u{202e}elpmaxe.knab</a>";

    assert_eq!(
        notes(&outline(mail)),
        "text: one two three\nlink: https://elpmaxe.knab -> https://pay.example/\n"
    );
}

#[test]
fn a_click_on_the_area_of_a_link_opens_its_address() {
    // Wider than the window, so the page is drawn smaller.
    let (page, mut events) = open(
        "<body style='margin:0;color:black'><table width=900><tr><td style='padding:9px 30px'>
         <p>Some words before</p><a href='https://nord.example/a'>one</a>, then
         <a href='https://nord.example/b'>another one</a></table>",
    );
    let outline = block_on(page.outline()).expect("an outline");
    let link = outline.items.last().expect("a link");
    let [area] = link.areas[..] else {
        panic!("one line: {link:?}");
    };
    for x in [area.x + 1., area.x + area.width - 1.] {
        page.point(Pointer::Down(x, area.y + area.height / 2.));
        page.point(Pointer::Up(x, area.y + area.height / 2.));
    }
    let mut opened = Vec::new();
    while opened.len() < 2 {
        if let PageEvent::Open(address) = block_on(support::next(&mut events)) {
            opened.push(address);
        }
    }
    assert_eq!(opened, ["https://nord.example/b"; 2]);
}

#[test]
fn the_ring_stands_around_the_link_of_that_number() {
    let link = "<a href='https://nord.example/'>panel</a>";
    let (page, mut events) = open(&format!("<p>{link}</p><p>and</p><p>{link}</p>"));
    let outline = block_on(page.outline()).expect("an outline");
    let area = outline.items.last().expect("the second link").areas[0];
    page.focus_link(Some(1));

    let corner = |tile: &letter_html::Tile, area: &letter_html::Area| {
        let (row, column) = (area.y as usize - 3, area.x as usize + 4);
        let start = (row * tile.width as usize + column) * 4;
        tile.pixels[start..start + 3].to_vec()
    };
    let ink = [0xff, 0xaa, 0x88];
    let tile = loop {
        // Tiles from before the ring come first.
        if let PageEvent::Tile(tile) = block_on(support::next(&mut events))
            && corner(&tile, &area) == ink
        {
            break tile;
        }
    };
    assert_ne!(corner(&tile, &outline.items[0].areas[0]), ink);
}

#[test]
fn an_outline_follows_the_width_of_the_page() {
    let (page, _events) = open(&format!("<p>{}</p>", "word ".repeat(60)));
    let before = block_on(page.outline()).expect("an outline");
    page.set_look(look(200.));
    let after = block_on(page.outline()).expect("an outline");

    assert_eq!(notes(&before), notes(&after));
    assert!(after.items[0].areas.len() > before.items[0].areas.len());
    let is_within = |area: &letter_html::Area| area.x + area.width <= 200.;
    assert!(after.items[0].areas.iter().all(is_within));
}

#[test]
fn hostile_markup_is_read_or_refused() {
    let link = "<a href='https://ads.example/'>x</a>";
    let long = format!("<p style='white-space:nowrap'>{}</p>", link.repeat(1000));
    let boxes = "<b style='display:inline-block'>x</b>".repeat(1000);
    let deep = "<div style='overflow:hidden'>".repeat(400) + link;

    assert_eq!(outline(&long).items.len(), 1000);
    assert_eq!(outline(&boxes).items.len(), 1000);
    assert_eq!(outline(&deep).items.len(), 1);

    for refused in ["<div>".repeat(600), "<i>x</i>".repeat(30_000)] {
        let (page, _events) = open(&refused);
        assert!(block_on(page.outline()).is_err(), "nobody waits for ever");
    }
}

#[test]
fn headings_and_links_are_found_in_the_text_of_the_mail() {
    let outline = outline(
        "<h1>Your <a href='https://shop.example/1'>order</a></h1><p>Ordered today.</p>\
         <p><a href='https://shop.example/2'>Gone</a> <a href='https://shop.example/3'>order</a></p>",
    );
    let text = "YOUR\nORDER\n\nOrdered today, see the order.";

    let places = outline.places_in(text);

    let places: Vec<_> = places
        .into_iter()
        .map(|(item, place)| (item.kind.clone(), place))
        .collect();
    let link = |number| OutlineKind::Link(format!("https://shop.example/{number}"));
    assert_eq!(
        places,
        [
            (OutlineKind::Heading(1), 0..10),
            (link(1), 5..10),
            (link(3), 35..40),
        ]
    );
}
