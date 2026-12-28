use letter_core::{Gap, Protection};

use super::{message, parts};

#[test]
fn encrypted_messages_are_recognised() {
    let pgp = message(
        "multipart/encrypted; boundary=b; protocol=\"application/pgp-encrypted\"",
        parts(&[
            "Content-Type: application/pgp-encrypted\r\n\r\nVersion: 1",
            "Content-Type: application/octet-stream; name=encrypted.asc\r\n\r\nxx",
        ]),
    );
    let smime = message("application/pkcs7-mime; smime-type=enveloped-data", "xx");
    let inline = message(
        "text/plain",
        "-----BEGIN PGP MESSAGE-----\r\n\r\nxx\r\n-----END PGP MESSAGE-----",
    );

    for encrypted in [pgp, smime, inline] {
        assert_eq!(encrypted.content.protection, Protection::Encrypted);
        assert!(encrypted.content.gaps.contains(&Gap::Encrypted));
    }
}

#[test]
fn a_signature_is_named_and_is_no_document() {
    let signed = message(
        "multipart/signed; boundary=b; protocol=\"application/pkcs7-signature\"",
        parts(&[
            "Content-Type: text/plain\r\n\r\nHello",
            "Content-Type: application/pkcs7-signature; name=smime.p7s\r\n\r\nxx",
        ]),
    )
    .content;
    assert_eq!(signed.protection, Protection::Signed);
    assert!(signed.gaps.is_empty());
    assert!(signed.attachments.iter().all(|file| file.is_signature()));

    // Here the text is inside the signature.
    let wrapped = message(
        "application/pkcs7-mime; smime-type=signed-data; name=smime.p7m",
        "xx",
    )
    .content;
    assert_eq!(wrapped.protection, Protection::Signed);
    assert_eq!(wrapped.gaps, [Gap::File("smime.p7m".into())]);
}

#[test]
fn a_file_in_place_of_the_text_was_not_read() {
    let pdf = "Content-Type: application/pdf; name=offer.pdf\r\n\r\nPDF";
    let silent = message("multipart/mixed; boundary=b", parts(&[pdf]));
    assert_eq!(silent.content.gaps, [Gap::File("offer.pdf".into())]);

    let text = "Content-Type: text/plain\r\n\r\nSee attachment";
    let speaking = message("multipart/mixed; boundary=b", parts(&[text, pdf]));
    assert!(speaking.content.gaps.is_empty());
}

#[test]
fn a_picture_name_cannot_hide_a_file() {
    let page = "Content-Type: text/html\r\n\r\n<img src=\"cid:1@x\">";
    let file = "Content-Type: application/pdf; name=bill.pdf\r\nContent-ID: <1@x>\r\n\r\nPDF";

    let content = message("multipart/related; boundary=b", parts(&[page, file])).content;

    assert_eq!(content.attachments[0].name, "bill.pdf");
}

#[test]
fn a_bounce_names_the_message_that_did_not_arrive() {
    let bounce = |action: &str| {
        message(
            "multipart/report; report-type=delivery-status; boundary=b",
            parts(&[
                "Content-Type: text/plain\r\n\r\nYour message could not be delivered",
                &format!(
                    "Content-Type: message/delivery-status\r\n\r\n\
                     Reporting-MTA: dns; mx.example.net\r\n\r\n\
                     Final-Recipient: rfc822; Bob@example.net\r\nAction: {action}\r\n\
                     Status: 5.1.1 (no user)\r\nDiagnostic-Code: smtp; 550 5.1.1\r\n\tNo such user"
                ),
                "Content-Type: message/rfc822\r\n\r\nMessage-ID: <sent@example.com>\r\n\r\nHi",
            ]),
        )
        .content
        .failure
    };

    let failure = bounce("failed").expect("a failure");
    assert_eq!(failure.message_id.as_deref(), Some("sent@example.com"));
    assert_eq!(failure.recipient.as_deref(), Some("bob@example.net"));
    assert_eq!(failure.status, "5.1.1");
    assert_eq!(failure.explanation, "550 5.1.1 No such user");
    assert!(bounce("failed (after 5 days)").is_some());
    assert_eq!(bounce("delayed"), None);
}
