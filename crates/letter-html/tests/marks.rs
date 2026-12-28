//! Words that the rules read are marked in the page that a person sees.

use futures::{StreamExt, channel::mpsc::UnboundedReceiver, executor::block_on};
use letter_html::{Area, Mark, PageEvent, Phrase, Tile};

mod support;

use support::open;

const READ: &str = "Dear customer,\nreply within 24 hours. Otherwise web-1 is locked.";
const DESIGN: &str = "<body style='margin:0;font:20px sans-serif'>
    <table><tr><td style='padding:20px'>Dear customer,</td></tr>
    <tr><td style='background:#101010;color:#fff;padding:20px'>reply <b>within
    24</b> hours. Otherwise web-1 is locked.</td></tr></table>";

fn mark(id: u64, words: &str) -> Mark {
    let start = READ.find(words).expect("words of the text");
    let phrase = Phrase::cut(READ, start..start + words.len()).expect("words");
    Mark { id, phrase }
}

fn marked(events: &mut UnboundedReceiver<PageEvent>) -> Vec<(u64, Vec<Area>)> {
    block_on(async {
        loop {
            match events.next().await.expect("the page answers") {
                PageEvent::Marked(places) => return places,
                PageEvent::Failed => panic!("the page could not be shown"),
                _ => {}
            }
        }
    })
}

fn next_tile(events: &mut UnboundedReceiver<PageEvent>) -> Tile {
    block_on(async {
        loop {
            if let Some(PageEvent::Tile(tile)) = events.next().await {
                return tile;
            }
        }
    })
}

#[test]
fn words_are_found_across_tags_and_hidden_ones_are_not() {
    let (page, mut events) = open(DESIGN);

    page.mark(vec![mark(1, "within 24 hours"), mark(2, "Otherwise web-1")]);
    let places = marked(&mut events);

    assert_eq!(places[0].1.len(), 1, "one line: {places:?}");
    let area = places[0].1[0];
    assert!(area.x > 40. && area.y > 60. && area.width > 80., "{area:?}");

    let hidden = "<p>Dear customer,</p><img alt='reply within 24 hours'>
        <p style='opacity:0'>reply within 24 hours</p>";
    let (page, mut events) = open(hidden);
    page.mark(vec![mark(1, "within 24 hours")]);
    assert_eq!(marked(&mut events), [(1, Vec::new())]);
}

#[test]
fn hidden_words_do_not_shift_a_mark_to_another_place() {
    let words = "within 24 hours";
    let read = format!("{words}\n{words}\n{words}");
    let (page, mut events) = open(&format!(
        "<div style='font-size:1px'>{words}</div><p>{words}</p><p>{words}</p>"
    ));
    let found = block_on(page.find(words)).expect("an answer").places;
    let marks = read.match_indices(words).enumerate().map(|(id, (at, _))| {
        let phrase = Phrase::cut(&read, at..at + words.len()).expect("words");
        Mark {
            id: id as u64,
            phrase,
        }
    });
    page.mark(marks.collect());

    let places = marked(&mut events).into_iter().map(|(_, areas)| areas);
    // The hidden one is shown where the same words can be seen.
    assert_eq!(
        places.collect::<Vec<_>>(),
        [&found[0], &found[0], &found[1]].map(Clone::clone)
    );
}

#[test]
fn the_pen_keeps_light_letters_on_dark_paper_readable() {
    let (page, mut events) = open(DESIGN);
    page.mark(vec![mark(1, "within 24 hours")]);
    let area = marked(&mut events)[0].1[0];
    page.activate(Some(1));

    let (row, column) = ((area.y + 1.) as usize, area.x as usize + 1);
    let ground = |tile: &Tile| {
        let start = (row * tile.width as usize + column) * 4;
        [0, 1, 2].map(|part| tile.pixels[start + part])
    };
    // Tiles from before the mark come first.
    while ground(&next_tile(&mut events)) != [0x10, 0x62, 0x7f] {}
}
