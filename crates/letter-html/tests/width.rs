//! Designs that are wider than the window. Each has a red right edge.

mod support;

use futures::executor::block_on;
use letter_html::{PageEvent, Tile};

const EDGE: &str = "<div style='width:700px;height:60px;border-right:40px solid #f00'>Offer</div>";

/// The first tile of a page in a window 600 pixels wide.
fn drawn(markup: &str) -> Tile {
    let markup = format!("<body style='margin:0;background:#fff'>{markup}");
    let (_page, mut events) = support::open(&markup);
    block_on(async {
        loop {
            match support::next(&mut events).await {
                PageEvent::Tile(tile) => return tile,
                PageEvent::Failed => panic!("the page failed"),
                _ => {}
            }
        }
    })
}

fn width_of_edge(tile: &Tile) -> usize {
    let (pixels, _) = tile.pixels.as_chunks::<4>();
    let row = pixels.iter().skip(10 * tile.width as usize);
    let row = row.take(tile.width as usize);
    row.filter(|pixel| pixel[2] > 200 && pixel[1] < 60).count()
}

#[test]
fn a_design_wider_than_the_window_is_shown_to_its_right_edge() {
    let cell = format!("<table width='100%' cellspacing=0 cellpadding=0><tr><td>{EDGE}");
    let frame = format!("<div style='overflow:hidden'>{EDGE}</div>");
    // The words end long before the border does.
    let border = "<table width='100%' cellspacing=0 cellpadding=0><tr><td>\
        <table width=740 cellspacing=0 cellpadding=24 style='border-right:40px solid #f00'>\
        <tr><td>Offer</table></table>";
    for markup in [EDGE, &cell, &frame, border] {
        let edge = width_of_edge(&drawn(markup));
        assert!((30..38).contains(&edge), "{edge} in {markup}");
    }
}

#[test]
fn what_the_sender_put_out_of_sight_shrinks_nothing() {
    let edge = "<div style='height:60px;border-right:40px solid #f00'>Offer</div>";
    let beside = "<div style='position:absolute;left:900px;width:300px'>Next offer</div>";
    let strip = "<div style='width:300px;overflow:hidden'><div style='width:900px'>Offers</div>";
    for hidden in [beside, strip] {
        let markup =
            format!("<table width='100%' cellspacing=0 cellpadding=0><tr><td>{edge}{hidden}");
        assert_eq!(width_of_edge(&drawn(&markup)), 40, "{hidden}");
    }
}

/// Seventy signs of a link fill a window, and nobody reads them.
#[test]
fn a_long_address_breaks_and_leaves_the_size_of_the_words() {
    let edge = "<div style='height:60px;border-right:40px solid #f00'>Reset</div>";
    let link = format!("https://shop.example/reset?token={}", "a7f".repeat(60));
    let markup = format!(
        "<table width='100%' cellspacing=0 cellpadding=0><tr><td>{edge}<a href='{link}'>{link}</a>"
    );
    assert_eq!(width_of_edge(&drawn(&markup)), 40);
}

#[test]
fn a_box_as_wide_as_the_window_and_its_padding_shrinks_once() {
    let markup = "<table width='100%' cellspacing=0 cellpadding=0><tr><td>\
        <div style='width:100%;height:60px;padding:0 20px;border-right:40px solid #f00'>Offer";
    let edge = width_of_edge(&drawn(markup));
    // 680 pixels in a window of 600.
    assert!((34..37).contains(&edge), "{edge}");
}

#[test]
fn a_design_from_right_to_left_is_shown_to_its_left_edge() {
    let markup = "<div dir=rtl><table width='100%' cellspacing=0 cellpadding=0><tr><td>\
        <div style='width:700px;height:60px;border-left:40px solid #f00'>\u{5e9}\u{5dc}</div>";
    let edge = width_of_edge(&drawn(markup));
    assert!((30..38).contains(&edge), "{edge}");
}
