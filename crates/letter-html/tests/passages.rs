//! A page with other words in it.

mod support;

use letter_html::{NewWords, OutlineItem, OutlineKind, PageEvent};
use support::{look, open};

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
        id: passages[1].id,
        text: text.to_owned(),
        links: vec![place, None],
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
