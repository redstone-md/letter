//! A page with other words in it.

mod support;

use letter_html::{Area, NewWords, OutlineItem, OutlineKind, PageEvent, Tile};
use support::{look, next, open};

const MAIL: &str = r#"<div style="background:#123456"><h1>Vaše  objednávka</h1>
    <p><b>Pozor:</b> balík je na cestě, <a href="https://example.com/track">sledujte ho zde</a>
    nebo <a href="https://example.com/help">napište nám</a>.</p>
    <p style="display:none">Skrytý text</p>
    <ul><li>Knihy</li></ul></div>"#;

fn links(items: &[OutlineItem]) -> Vec<(&str, &str)> {
    items
        .iter()
        .filter_map(|item| match &item.kind {
            OutlineKind::Link(address) => Some((item.text.as_str(), address.as_str())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn other_words_leave_the_links_and_go_away_again() {
    let (page, mut events) = open(MAIL);
    let passages = page.passages().await.expect("the text");
    let texts: Vec<_> = passages.iter().map(|it| it.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Vaše objednávka",
            "Pozor: balík je na cestě, sledujte ho zde nebo napište nám.",
            "Knihy",
        ]
    );
    let links_in: Vec<_> = passages[1]
        .links
        .iter()
        .map(|it| &texts[1][it.clone()])
        .collect();
    assert_eq!(links_in, ["sledujte ho zde", "napište nám"]);

    let text = "Внимание: посылка в пути, следите здесь или пишите.";
    let place = text
        .find("следите здесь")
        .map(|at| at..at + "следите здесь".len());
    page.put(vec![NewWords {
        passage: passages[1].clone(),
        text: text.to_owned(),
        links: vec![place, None],
        guessed: Vec::new(),
    }]);
    // Other colours need a new document; the words must still be there.
    let mut other = look(600.);
    other.font_size = 20.;
    other.colors.text = 0xeeeeee;
    page.set_look(other);
    let outline = page.outline().await.expect("the page");
    assert_eq!(
        links(&outline.items),
        [
            ("следите здесь", "https://example.com/track"),
            // Its place was lost, so it stays with its own words.
            ("napište nám", "https://example.com/help"),
        ]
    );
    let words: Vec<_> = outline.items.iter().map(|it| it.text.as_str()).collect();
    assert!(words.contains(&"Внимание: посылка в пути,"), "{words:?}");
    assert!(words.contains(&"или пишите."), "{words:?}");
    let again = page.passages().await.expect("the text");
    assert_eq!(again, passages);

    page.restore();
    let outline = page.outline().await.expect("the page");
    assert_eq!(links(&outline.items)[0].0, "sledujte ho zde");
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event, PageEvent::Failed));
    }
}

/// Two prices must never become one, and none may lose its look.
#[tokio::test]
async fn a_price_is_not_glued_and_the_new_one_is_not_struck_out() {
    let cents = "<p>Cena <b>1 249<sup>00</sup> Kč</b> s DPH</p>";
    let styled = r#"<p>Cena 1 249 <span style="vertical-align:super"><sup>00</sup></span> Kč</p>"#;
    for mail in [cents, styled] {
        let (page, _events) = open(mail);
        assert_eq!(page.passages().await.expect("the text"), [], "{mail}");
    }

    let sale = r#"<p>Cena <del>1 990 Kč včetně DPH</del> 990 Kč, dříve
        <span style="text-decoration:line-through">2 490 Kč</span> v obchodě</p>"#;
    let (page, _events) = open(sale);
    let passages = page.passages().await.expect("the text");
    let texts: Vec<_> = passages.iter().map(|it| it.text.as_str()).collect();
    let apart = [
        "Cena",
        "1 990 Kč včetně DPH",
        "990 Kč, dříve",
        "2 490 Kč",
        "v obchodě",
    ];
    assert_eq!(texts, apart);

    let area = "<p>Byt má 65 m<sup>2</sup> a balkon</p>";
    let (page, _events) = open(area);
    let passages = page.passages().await.expect("the text");
    assert_eq!(passages[0].text, "Byt má 65 m2 a balkon");
}

#[tokio::test]
async fn words_are_put_only_where_the_page_still_says_the_same() {
    let mail = r#"<style>.small { display: none }
        @media (max-width: 480px) { .wide { display: none } .small { display: inline } }</style>
        <p>Dobrý den <span class="wide"><a href="https://example.com/a">Zaplatit fakturu</a></span>
        <span class="small"><a href="https://example.com/b">Platba</a> a
        <a href="https://example.com/c">Účet</a></span></p>"#;
    let (page, _events) = open(mail);
    let passages = page.passages().await.expect("the text");
    let text = "Добрый день Оплатить счёт";
    let start = text.find("Оплатить").expect("the link");
    page.put(vec![NewWords {
        passage: passages[0].clone(),
        text: text.to_owned(),
        links: vec![Some(start..text.len())],
        guessed: Vec::new(),
    }]);
    let outline = page.outline().await.expect("the page");
    assert_eq!(links(&outline.items)[0].0, "Оплатить счёт");

    let mut narrow = look(300.);
    narrow.font_size = 20.;
    page.set_look(narrow);
    let outline = page.outline().await.expect("the page");
    let shown: Vec<_> = links(&outline.items).iter().map(|link| link.0).collect();
    assert_eq!(shown, ["Platba", "Účet"]);
}

/// A reader has to see which words are not those of the sender.
#[tokio::test]
async fn guessed_words_have_dots_below_and_the_same_words_elsewhere_have_none() {
    let mail = "<body style='margin:0;font:20px sans-serif;color:#000'>
        <p style='margin:0'>zboží</p><p style='margin:0'>Dobrý den, zbo?í je zde</p>";
    let (page, mut events) = open(mail);
    let passages = page.passages().await.expect("the text");
    let text = "Dobrý den, zboží je zde";
    let start = text.find("zboží").expect("the word");
    page.put(vec![NewWords {
        passage: passages[1].clone(),
        text: text.to_owned(),
        links: Vec::new(),
        guessed: std::iter::once(start..start + "zboží".len()).collect(),
    }]);
    let found = page.find("zboží").await.expect("the places").places;
    page.find("").await.expect("no search");
    // Changes between dark and light in the rows at the foot of a word. Dots
    // have more than letters.
    let changes = |tile: &Tile, word: Area| {
        let foot = (word.y + word.height) as usize;
        let columns = word.x as usize..(word.x + word.width) as usize;
        let rows = (foot - 2..foot).map(|row| {
            let at = |column| (row * tile.width as usize + column) * 4;
            let dark: Vec<_> = columns.clone().map(|it| tile.pixels[at(it)] < 90).collect();
            dark.windows(2).filter(|two| two[0] != two[1]).count()
        });
        rows.max().unwrap_or_default()
    };
    loop {
        // Tiles from before the change come first.
        if let PageEvent::Tile(tile) = next(&mut events).await
            && changes(&tile, found[1][0]) > 15
        {
            assert_eq!(changes(&tile, found[0][0]), 0);
            break;
        }
    }
}
