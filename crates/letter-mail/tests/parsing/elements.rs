//! Elements that are rare in mail, and words that nobody can read.

use super::html;

/// The words, whether they are all, and where the page leads or loads from.
type Seen<'t> = (&'t str, bool, &'t [&'t str], &'t [&'t str]);

#[test]
fn nothing_of_a_rare_element_is_dropped_without_a_trace() {
    let pay = "https://pay.example/x";
    let cases: [(&str, Seen<'_>); 12] = [
        (
            "<svg><text>Locked</text></svg>",
            ("Hello\nLocked", true, &[], &[]),
        ),
        ("<svg><path d='M0 0'/></svg>", ("Hello", false, &[], &[])),
        (
            "<svg><foreignObject><p>Locked</p></foreignObject></svg>",
            ("Hello\n\nLocked", true, &[], &[]),
        ),
        (
            "<svg><image xlink:href='https://pay.example/x'/></svg>",
            ("Hello", true, &[], &[pay]),
        ),
        (
            "<select><option>Pay<option>Wait</select>",
            ("Hello\nPay\nWait", true, &[], &[]),
        ),
        (
            "<textarea>Pay &amp; <b>go</textarea>",
            ("Hello\nPay & <b>go", true, &[], &[]),
        ),
        (
            "<xmp>Locked &amp;</xmp>",
            ("Hello\nLocked &amp;", true, &[], &[]),
        ),
        (
            "<iframe srcdoc='<p>Locked'></iframe>",
            ("Hello", false, &[], &[]),
        ),
        (
            "<iframe src='https://pay.example/x'></iframe>",
            ("Hello", true, &[], &[pay]),
        ),
        (
            "<object data='https://pay.example/x'></object>",
            ("Hello", true, &[], &[pay]),
        ),
        (
            "<embed src='https://pay.example/x'>",
            ("Hello", true, &[], &[pay]),
        ),
        (
            "<form action='https://pay.example/x'><input type=submit value=Pay></form>",
            ("Hello\nPay", true, &[pay], &[]),
        ),
    ];
    for (page, expected) in cases {
        let read = html(&format!("Hello{page}"));
        let links: Vec<_> = read.links.iter().map(|link| link.target.as_str()).collect();
        let pictures: Vec<_> = read.pictures.iter().map(String::as_str).collect();
        let seen = (read.text.as_str(), read.is_complete, &*links, &*pictures);
        assert_eq!(seen, expected, "{page}");
    }
    let closed = html("Hello<details><summary>More</summary>Locked</details>");
    assert_eq!(
        (closed.text.as_str(), closed.is_complete),
        ("Hello\nMore\nLocked", false)
    );
}

#[test]
fn words_that_are_crossed_out_do_not_read_like_others() {
    for page in [
        "All is <s>well</s> now",
        "All is <del>well </del>now",
        "All is <span style='text-decoration:line-through'>well</span> now",
        "<style>.old{text-decoration:line-through}</style>All is <i class=old><s>well</s></i> now",
    ] {
        assert_eq!(html(page).text, "All is ~~well~~ now", "{page}");
    }
    assert_eq!(
        html("All is <s></s><s hidden>not</s>well").text,
        "All is well"
    );
}

#[test]
fn words_too_small_or_far_outside_the_page_are_not_read() {
    for style in [
        "font-size:1px",
        "font-size:0.05em",
        "position:absolute;left:-9999px",
        "top:-200em;position:fixed",
        "text-indent:-9999px",
        "opacity:0.01",
    ] {
        let read = html(&format!("<p>Hello<p style='{style}'>All is well"));
        assert_eq!(read.text, "Hello", "{style}");
    }
    for style in [
        "font-size:9px",
        "left:-9999px",
        "position:relative;left:-5px",
        "margin-left:-5px",
    ] {
        let read = html(&format!("<p>Hello<p style='{style}'>Locked"));
        assert_eq!(read.text, "Hello\n\nLocked", "{style}");
    }
}
