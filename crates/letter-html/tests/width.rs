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
