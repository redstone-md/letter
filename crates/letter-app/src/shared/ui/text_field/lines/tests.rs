use super::*;

/// `|` stands for the cursor.
fn enter(marked: &str) -> Option<String> {
    let cursor = marked.find('|').expect("a cursor");
    let text = marked.replacen('|', "", 1);
    break_line(&text, cursor).map(|change| shown(&text, &change))
}

fn shown(text: &str, change: &Change) -> String {
    let mut text = text.to_owned();
    text.replace_range(change.range.clone(), &change.text);
    text.insert(change.cursor, '|');
    text
}

#[test]
fn enter_goes_on_with_a_list_and_ends_it() {
    let cases = [
        ("- milk|", "- milk\n- |"),
        ("- milk\n- |", "- milk\n|"),
        ("• мо|локо", "• мо\n• |локо"),
        ("  1. a|\n  2. b\nend", "  1. a\n  2. |\n  3. b\nend"),
        ("> > said|", "> > said\n> > |"),
        ("> - a\n> - |", "> - a\n> |"),
        ("> |", "|"),
    ];
    for (before, after) in cases {
        assert_eq!(enter(before).as_deref(), Some(after), "{before}");
    }
    for plain in ["28. December|", "|- a", "-- |", "a > b|", "4294967295. x|"] {
        assert_eq!(enter(plain), None, "{plain}");
    }
    assert_eq!(erase_sign("a\n10) ", 6), Some(2..6));
    assert_eq!(erase_sign("- a", 3), None);
}

#[test]
fn a_selection_becomes_a_list_or_a_quote_and_back() {
    let turned = |text: &str, style| restyle(text, 0..text.len(), style).text;
    let text = "one\n\nдва";
    assert_eq!(turned(text, LineStyle::Numbers), "1. one\n\n2. два");
    assert_eq!(turned("1. one\n\n2. два", LineStyle::Numbers), text);
    assert_eq!(turned("1. one\n- two", LineStyle::Bullets), "- one\n- two");
    assert_eq!(turned(text, LineStyle::Quote), "> one\n> \n> два");
    assert_eq!(turned("> one\n> \n> два", LineStyle::Quote), text);

    let empty = restyle("a\n", 2..2, LineStyle::Bullets);
    assert_eq!(shown("a\n", &empty), "a\n- |");
    let inside = restyle("да нет", 4..4, LineStyle::Quote);
    assert_eq!(shown("да нет", &inside), "> да| нет");
}
