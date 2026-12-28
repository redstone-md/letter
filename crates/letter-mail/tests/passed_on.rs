//! What a quoted or forwarded message may bring into a new one.

use letter_accounts::{Account, Endpoint, Security};
use letter_mail::{
    Address, Draft, HtmlBody, MimeComposer, MimeParser, Original, OriginalText, ReadStage,
};

fn account(address: &str) -> Account {
    let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, address);
    Account::new("Me", address, endpoint(), endpoint()).expect("an account")
}

fn answer_to(markup: &str) -> String {
    let page = HtmlBody {
        markup: markup.into(),
        images: Vec::new(),
    };
    let draft = Draft {
        to: Address::parse_list("ann@example.net"),
        body: "My answer".into(),
        original: Some(Original::Quoted(OriginalText {
            html: Some(page),
            ..OriginalText::default()
        })),
        ..Draft::default()
    };
    let raw = MimeComposer.compose(&account("me@example.com"), &draft);
    let read = MimeParser.parse(&raw.expect("a message"), None, ReadStage::Complete);
    read.expect("a message").html.expect("a design").markup
}

#[test]
fn the_rules_of_an_original_do_not_reach_the_answer() {
    let answer = answer_to(
        "<style>
           /* a, b { */ body, html > body p, td.a:not(.b,.c) { color: red; position: fixed }
           @media (max-width: 600px) { div { display: none } @media print { * { color: red } } }
           @import 'https://track.example/a.css'; @font-face { src: url(https://track.example/f) }
           .x { background: url(https://track.example/1) } .y { color: u\\72l(https://track.example) }
           } .late { color: blue }
         </style>
         <p style='position:absolute;top:-300px;font-family:&quot;A&quot;;margin-top:-400px'>Hello</p>",
    );
    let (head, body) = answer.split_once("</head>").expect("a head");
    for rule in [
        ".letter-original,.letter-original p,.letter-original td.a:not(.b,.c){color:red;}",
        "@media (max-width: 600px){",
        ".letter-original div{display:none;}",
    ] {
        assert!(head.contains(rule), "{rule} in {head}");
    }
    assert!(body.contains("font-family:&quot;A&quot;;"), "{body}");
    for gone in ["track.example", "position", "margin-top", ".late"] {
        assert!(!answer.contains(gone), "{gone} in {answer}");
    }
    let (before, _) = body
        .split_once("class=\"letter-original\"")
        .expect("a frame");
    assert!(before.contains("My answer"));
}

/// Whoever reads the answer would tell the author of the original.
#[test]
fn an_answer_loads_nothing_that_does_not_travel_with_it() {
    let answer = answer_to(
        "<body background='https://track.example/0'>
         <img src='https://track.example/1' width=1 height=1>
         <img src='//track.example/2' alt='Our <new> offer' srcset='https://track.example/3 2x'>
         <table background=\"https://track.example/4\"><tr><td>Price</table>
         <input type=image src=https://track.example/5><video poster='https://track.example/6'>
         <svg><image href='https://track.example/7'/></svg>
         <div style='background:url(&quot;https://track.example/8&quot;)'>Text</div>
         <a href='https://shop.example/offer'>Shop</a>",
    );
    assert!(!answer.contains("track.example"), "{answer}");
    for kept in [
        "Our &lt;new&gt; offer",
        "Price",
        "Text",
        "https://shop.example/offer",
    ] {
        assert!(answer.contains(kept), "{kept} in {answer}");
    }
}

#[test]
fn a_message_does_not_name_this_computer() {
    let draft = Draft {
        to: Address::parse_list("ann@example.net"),
        ..Draft::default()
    };
    for (address, domain) in [
        ("me@example.com", "@example.com"),
        ("me@почта.example", "@xn--80a1acny.example"),
    ] {
        let mail = MimeComposer.prepare(&account(address), &draft);
        let id = mail.expect("a message").rfc_id;
        assert!(id.ends_with(domain), "{id}");
    }
}
