use super::*;

fn says(rule: Rule, words: &str) -> Reason {
    Reason {
        rule,
        value: ReasonValue::Quote(words.into()),
        source: None,
    }
}

#[test]
fn a_row_leads_with_the_consequence_and_says_nothing_twice() {
    let new = Reason {
        rule: Rule::NewText,
        value: ReasonValue::NeverSentBefore,
        source: None,
    };
    let reasons = [
        says(Rule::Loss, "copyright complaint"),
        says(Rule::Loss, "be locked"),
        says(Rule::Loss, "IP address may be locked"),
        says(Rule::DateAndRequest, "within 24 hours"),
        says(Rule::SecondOpinion, "Dear customer,"),
        new,
    ];
    let row = in_row(Vec::new(), &reasons, "Copyright complaint, web-1");
    assert_eq!(row.len(), 2);
    assert!(row[0].contains("IP address may be locked"), "{row:?}");
    assert!(!row[1].contains("24 hours"), "{row:?}");
    assert!(!row[1].contains("Dear customer"), "{row:?}");
}

#[test]
fn a_first_mail_is_not_compared_with_earlier_ones() {
    let doubt = |value| Reason {
        rule: Rule::Sender,
        value,
        source: None,
    };
    let doubts = [
        doubt(ReasonValue::SenderContradicted),
        doubt(ReasonValue::FirstMail),
    ];
    assert_eq!(said(&doubts).len(), 1);
    assert_eq!(said(&doubts[..1]).len(), 1);
    assert_ne!(said(&doubts)[0].words, said(&doubts[..1])[0].words);
}

#[test]
fn a_list_begins_with_the_sender_and_joins_what_means_the_same() {
    let reasons = [
        says(Rule::Loss, "account will be closed"),
        says(Rule::DateAndRequest, "in 14 days"),
        says(Rule::Loss, "all data is deleted"),
        Reason {
            rule: Rule::Sender,
            value: ReasonValue::SenderNotConfirmed,
            source: None,
        },
    ];
    let lines = said(&reasons);
    let symbols: Vec<_> = lines.iter().map(|line| line.symbol).collect();
    let expected = [IconName::Spam, IconName::Warning, IconName::Calendar];
    assert_eq!(symbols, expected);
    assert!(lines[1].words.contains("all data is deleted"));
}

/// Without its sentence the row would only say that nobody understood it.
#[test]
fn a_row_quotes_what_the_small_reader_noticed() {
    let sentence = "the cellar is full of water";
    let reasons = [
        Reason {
            rule: Rule::Sender,
            value: ReasonValue::FirstMail,
            source: None,
        },
        says(Rule::SecondOpinion, sentence),
    ];
    let row = in_row(Vec::new(), &reasons, "News from the house");
    assert!(row[0].contains(sentence), "{row:?}");
}

#[test]
fn a_row_tells_of_missing_text_only_where_no_words_were_found() {
    let gap = Reason {
        rule: Rule::NotReadHere,
        value: ReasonValue::NotRead(Gap::MiddleMissing),
        source: None,
    };
    let alone = in_row(Vec::new(), std::slice::from_ref(&gap), "Report");
    assert_eq!(alone, [reason_words(&gap)]);
    let row = in_row(Vec::new(), &[says(Rule::Loss, "be locked"), gap], "Report");
    assert_eq!(row, [quote("be locked")]);
}
