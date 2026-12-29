//! Find in page.

use futures::executor::block_on;
use letter_html::{Found, PageEvent};

mod support;

use support::{look, next, open};

const MAIL: &str = "<p>Dear customer, the IP is locked.</p>
    <p style='display:none'>locked</p>
    <p>L<b>OCK</b>ED means that\n nobody reaches it. Unlocked it will be on Friday.</p>";

#[test]
fn words_are_found_across_tags_and_hidden_ones_are_not() {
    let (page, _events) = open(MAIL);

    let found = block_on(page.find("locked")).expect("an answer");

    assert_eq!((found.total, found.places.len()), (3, 3));
    assert!(found.places.iter().all(|areas| areas.len() == 1));
    let [first, second, third] = [0, 1, 2].map(|index| found.places[index][0]);
    assert!(first.x > 100. && second.x < 5. && second.y > first.y);
    assert!(third.x > second.x + second.width && third.y == second.y);

    let of = |words: &str| block_on(page.find(words)).expect("an answer").total;
    assert_eq!(of("  that nobody "), 1);
    assert_eq!(of("nowhere"), 0);
    assert_eq!(of(" "), 0);
}

#[test]
fn words_over_a_line_end_have_an_area_in_each_line() {
    let (page, _events) = open(MAIL);
    page.set_look(look(120.));

    let found = block_on(page.find("customer, the IP is locked")).expect("an answer");

    assert!(found.places[0].len() > 1, "{found:?}");
}

#[test]
fn found_words_are_drawn_marked_until_the_search_ends() {
    let (page, mut events) = open("<p>locked and locked</p>");
    let found = page.find("locked");
    // Nobody has to wait for the answer to choose.
    page.choose(Some(1));
    let found = block_on(found).expect("an answer");

    let mut wait_for = |colors: [[u8; 3]; 2]| {
        loop {
            let PageEvent::Tile(tile) = block_on(next(&mut events)) else {
                continue;
            };
            let ground = |areas: &Vec<letter_html::Area>| {
                let row = (areas[0].y + areas[0].height - 1.) as usize;
                let start = (row * tile.width as usize + areas[0].x as usize + 2) * 4;
                [0, 1, 2].map(|part| tile.pixels[start + part])
            };
            if [&found.places[0], &found.places[1]].map(ground) == colors {
                return;
            }
        }
    };
    let (paper, pen, strong) = (
        [0x33, 0x22, 0x11],
        // On dark paper the pen only lightens.
        [0x33, 0x54, 0x6b],
        [0x33, 0x62, 0x7f],
    );
    wait_for([pen, strong]);
    drop(page.find(""));
    wait_for([paper, paper]);
}

#[test]
fn a_letter_that_stands_everywhere_is_counted_but_not_placed_everywhere() {
    let (page, _events) = open(&format!("<pre>{}</pre>", "a".repeat(50_000)));

    let found = block_on(page.find("a")).expect("an answer");

    assert_eq!((found.total, found.places.len()), (50_000, Found::MOST));
}
