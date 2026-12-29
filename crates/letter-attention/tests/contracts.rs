//! What `mail.db` stores of an analysis comes back unchanged.

use letter_attention::{
    CaseChange, ContentMark, Facts, Finding, GateAnswer, Loss, MailKind, OrganisationId, Party,
    Place, Placement, Proof, Proven, Reason, ReasonValue, Relation, Rule, SenderFacts, Standing,
    TextFacts, UnclearGroup, What, read_records, write_records,
};
use letter_core::{FactRecord, SectionKind, SourceRange, TextPart};

const SOURCE: SourceRange = SourceRange {
    part: TextPart::Plain,
    start: 10,
    end: 31,
};

fn analysis() -> (Facts, Placement) {
    let party = Party::Organisation(OrganisationId::new("Host.example."));
    let facts = Facts {
        kind: MailKind::Infrastructure,
        sender: SenderFacts {
            party: party.clone(),
            name: "Host Nord".into(),
            address: "abuse@host.example".into(),
            standing: Standing::Proven,
            proof: Proof::ServerResults,
            relation: Relation::KnownOrganisation,
            is_forwarded_by_me: false,
            answers_go_elsewhere: false,
        },
        text: TextFacts {
            findings: vec![Finding {
                what: What::Loss(Loss::Suspended),
                source: SOURCE,
                section: SectionKind::Newest,
                counts: true,
            }],
            ..TextFacts::default()
        },
        prints: Vec::new(),
        is_addressed_to_me: true,
        recipients: 1,
        is_bulk: false,
        answers: None,
        appointment: None,
        failure: None,
        gaps: Vec::new(),
        state: None,
        has_unclear_state: false,
        figures: Vec::new(),
        marks: vec![ContentMark::Code],
    };
    let placement = Placement {
        place: Place::Unclear,
        reasons: vec![
            Reason {
                rule: Rule::Loss,
                value: ReasonValue::Quote("the IP may be locked".into()),
                source: Some(SOURCE),
            },
            Reason {
                rule: Rule::NewText,
                value: ReasonValue::NeverSentBefore,
                source: None,
            },
        ],
        rule_version: 1,
        case: CaseChange::None,
        alert: None,
        group: Some(UnclearGroup::FirstSeen(party)),
        gate: Some(GateAnswer::Refused(Proven::HasEveryRequiredSentence)),
    };
    (facts, placement)
}

#[test]
fn an_analysis_survives_its_storage() {
    let (facts, placement) = analysis();

    let records = write_records(&facts, &placement).expect("records");
    let stored = read_records(&records);

    assert_eq!(records[0].source, Some(SOURCE));
    assert_eq!(stored.reasons, placement.reasons);
    assert_eq!(stored.facts, Some(facts));
    assert_eq!(stored.group, placement.group);
    assert_eq!(stored.gate, placement.gate);
    let words = |kind| {
        records
            .iter()
            .find(|it| it.kind == kind)
            .map(|it| it.value.as_str())
    };
    assert_eq!(words(FactRecord::TYPE), Some("infrastructure"));
    assert_eq!(words(FactRecord::MARK), Some("code"));
}

#[test]
fn an_unknown_line_does_not_hide_the_others() {
    let (facts, placement) = analysis();
    let mut records = write_records(&facts, &placement).expect("records");
    records.insert(
        0,
        FactRecord {
            kind: "reason".into(),
            value: r#"{"rule":"from_the_future"}"#.into(),
            source: None,
        },
    );

    assert_eq!(read_records(&records).reasons, placement.reasons);
}
