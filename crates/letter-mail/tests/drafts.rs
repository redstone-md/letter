//! What a draft becomes on its way out, and how it is stored.

use letter_accounts::{Account, Endpoint, OwnAddress, Security};
use letter_mail::{
    Address, AttachedFile, Draft, HtmlBody, InlineImage, MimeComposer, Original, OriginalText,
};

fn account() -> Account {
    let endpoint = || Endpoint::new("127.0.0.1", 1, Security::Plain, "me@example.com");
    let mut account =
        Account::new("Me", "me@example.com", endpoint(), endpoint()).expect("an account");
    account.signature = "Private".into();
    let mut alias = OwnAddress::new("sales@example.org").expect("an address");
    alias.signature = Some("Sales team".into());
    account.set_address(alias).expect("an own address");
    account
}

#[test]
fn an_alias_sends_under_its_own_name_and_blind_copies_stay_blind() {
    let draft = Draft {
        from: Some(Address::new("", "sales@example.org")),
        to: Address::parse_list("ann@example.net"),
        bcc: Address::parse_list("Ann <ann@example.net>, Скрытый <hidden@example.net>"),
        body: "Hello".into(),
        ..Draft::default()
    };

    let mail = MimeComposer.prepare(&account(), &draft).expect("a mail");

    assert_eq!(mail.sender, "sales@example.org");
    assert_eq!(mail.recipients, ["ann@example.net", "hidden@example.net"]);
    let raw = String::from_utf8(mail.raw.clone()).expect("text");
    assert!(raw.contains(&format!("Message-ID: <{}>", mail.rfc_id)));
    assert!(mail.rfc_id.ends_with("@example.org"), "{}", mail.rfc_id);
    assert!(raw.contains("Sales team") && !raw.contains("Private"));
    assert!(!raw.contains("hidden@example.net") && !raw.to_lowercase().contains("bcc:"));

    // The copy on this computer names them and is the same message otherwise.
    let own = String::from_utf8(mail.own_copy()).expect("text");
    let (header, rest) = own.split_at(own.len() - raw.len());
    assert_eq!(rest, raw);
    assert!(
        header.starts_with("Bcc: ") && header.ends_with("\r\n"),
        "{header}"
    );
    assert!(header.contains("<hidden@example.net>"), "{header}");
}

#[test]
fn an_unfinished_draft_can_be_copied_but_not_sent() {
    let draft = Draft {
        bcc: Address::parse_list("hidden@example.net"),
        body: "To be continued".into(),
        ..Draft::default()
    };

    let copies = [0, 1].map(|_| MimeComposer.draft_copy(&account(), &draft).expect("a copy"));

    assert_ne!(copies[0].rfc_id, copies[1].rfc_id);
    assert!(String::from_utf8_lossy(&copies[0].raw).contains("hidden@example.net"));
    // A copy that quietly lost somebody would be sent to too few.
    let unfinished = Draft {
        bcc: Address::parse_list("hidden@example.net, hid"),
        ..draft.clone()
    };
    assert!(MimeComposer.draft_copy(&account(), &unfinished).is_err());
    let empty = Draft {
        bcc: Vec::new(),
        ..draft
    };
    assert!(MimeComposer.draft_copy(&account(), &empty).is_ok());
    assert!(MimeComposer.prepare(&account(), &empty).is_err());
}

#[test]
fn a_foreign_address_cannot_send() {
    let draft = Draft {
        from: Some(Address::new("Ann", "ann@example.net")),
        to: Address::parse_list("bob@example.net"),
        ..Draft::default()
    };

    assert!(MimeComposer.prepare(&account(), &draft).is_err());
}

#[test]
fn files_and_pictures_return_to_their_places() {
    let html = |id: &str| HtmlBody {
        markup: format!("<img src=\"cid:{id}\">"),
        images: vec![InlineImage {
            content_id: id.into(),
            data: vec![1, 2, 3],
        }],
    };
    let whole = Draft {
        html: Some(html("mine")),
        original: Some(Original::Quoted(OriginalText {
            html: Some(html("theirs")),
            ..OriginalText::default()
        })),
        files: vec![AttachedFile {
            name: "plan.pdf".into(),
            data: vec![4],
        }],
        ..Draft::default()
    };

    let mut draft = whole.clone();
    let files = draft.take_files();
    assert_eq!(files.len(), 3);
    assert!(draft.files.is_empty() && draft != whole);
    draft.put_files(files);

    assert_eq!(draft, whole);
}
