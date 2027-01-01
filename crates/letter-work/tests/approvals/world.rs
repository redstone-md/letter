//! From the bytes of a mail to its place, with the real parser, rules and
//! store.

use std::sync::Arc;

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use letter_attention::{
    Act, AlertBook, Approvals, Case, CaseId, DecidedBy, Evidence, Example, FoundIn, History,
    IncidentWatch, Ledger, NewApproval, Placement, QuietPreview, QuietProposal, Receiver,
    SenderCheck, SpamOpinion, Thread, Triage, WordRules,
};
use letter_core::{AccountId, AddressPattern, MessageKey};
use letter_mail::{MimeParser, ReadStage};
use letter_work::WorkStore;

const ME: &str = "ops@me.example";

pub fn hour(hours: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2027-01-04T08:00:00Z".parse().expect("a date");
    start + TimeDelta::hours(hours)
}

/// A mail with a page alone, as most providers send it.
pub fn page(at: i64, subject: &str, markup: &str) -> (String, DateTime<Utc>) {
    let at = hour(at);
    let date = at.to_rfc2822();
    let head = format!(
        "Received: from out.hostnord.example (out.hostnord.example [198.51.100.9])\n\
         \tby mx.me.example (Postfix) with ESMTPS id 4XyZ; {date}\n\
         Authentication-Results: mx.me.example; dkim=pass header.d=hostnord.example\n\
         From: Host Nord <support@hostnord.example>\nTo: Alex Novak <{ME}>\n\
         Message-ID: <{}@hostnord.example>\nDate: {date}\nSubject: {subject}\n\
         MIME-Version: 1.0\nContent-Type: text/html; charset=utf-8\n\n",
        at.timestamp()
    );
    ((head + markup).replace('\n', "\r\n"), at)
}

pub struct Mailbox {
    triage: Triage,
    watch: IncidentWatch,
    work: Arc<WorkStore>,
}

impl Mailbox {
    pub fn new() -> Self {
        let work = Arc::new(WorkStore::in_memory().expect("a store"));
        work.set_read_back_to(&AccountId::from_address(ME), hour(-365 * 24))
            .expect("saved");
        let senders = Arc::new(SenderCheck::new(work.clone()));
        let words = Arc::new(WordRules::new());
        let triage = Triage::new(words, senders, work.clone(), work.clone());
        Self {
            triage: triage.with_approvals(work.clone()),
            watch: IncidentWatch::new(work.clone()),
            work,
        }
    }

    pub fn deliver(&self, raw: &(String, DateTime<Utc>)) -> Placement {
        let Example { evidence, facts } = self.example(raw);
        let placement = self.triage.place(&evidence, &facts).expect("a place");
        let seen = self.triage.observation(&evidence, &facts);
        self.work.record(&seen).expect("recorded");
        self.work
            .apply(&evidence.key, raw.1, &placement.case)
            .expect("applied");
        if let Some(case) = self.watch.heard(&evidence, &facts).expect("heard") {
            self.watch
                .settle(&*self.work, raw.1, case)
                .expect("settled");
        }
        placement
    }

    /// What the program does once a minute; the cases it opened.
    pub fn watch(&self, now: DateTime<Utc>) -> Vec<Case> {
        let broken = self.watch.check(now).expect("checked");
        let tell = |pattern| self.watch.tell(&*self.work, &*self.work, now, pattern);
        broken
            .iter()
            .map(|pattern| self.case(tell(pattern).expect("told")))
            .collect()
    }

    pub fn case(&self, id: CaseId) -> Case {
        self.work.case(id).expect("asked").expect("a case")
    }

    pub fn alerts_of(&self, case: CaseId) -> usize {
        let due = self.work.due().expect("asked");
        due.iter()
            .filter(|alert| alert.request.case == Some(case))
            .count()
    }

    pub fn propose(&self, mails: &[(String, DateTime<Utc>)]) -> QuietProposal {
        let examples: Vec<_> = mails.iter().map(|raw| self.example(raw)).collect();
        let party = examples[0].facts.sender.party.clone();
        let preview = QuietPreview::new(self.work.clone());
        preview.propose(&party, &examples).expect("a proposal")
    }

    /// Accepts what the preview ticked.
    pub fn make_quiet(&self, proposal: QuietProposal) {
        let ticked = proposal.texts.into_iter().filter(|text| text.is_ticked);
        let approval = NewApproval {
            by: DecidedBy::You,
            act: Act::Quiet,
            party: proposal.party,
            texts: ticked.map(|text| text.text).collect(),
            trial_until: None,
        };
        self.work.approve(hour(0), &approval).expect("approved");
    }

    fn example(&self, (raw, at): &(String, DateTime<Utc>)) -> Example {
        let message = MimeParser
            .parse(raw.as_bytes(), Some(*at), ReadStage::Complete)
            .expect("a message");
        let evidence = Evidence {
            key: MessageKey::of(AccountId::from_address(ME), &message.content),
            content: message.content,
            arrival: message.arrival,
            found_in: FoundIn::Inbox,
            is_outgoing: false,
            receiver: Receiver {
                own_addresses: vec![AddressPattern::from(ME.to_owned())],
                forwarders: Vec::new(),
                reached_under: Vec::new(),
                imap_host: "imap.me.example".into(),
                result_servers: vec!["mx.me.example".into()],
                has_no_results: false,
                time_zone: chrono_tz::Europe::Prague,
                end_of_work: NaiveTime::from_hms_opt(18, 0, 0).expect("a time"),
            },
            thread: Thread::default(),
            signatures: None,
            spam: SpamOpinion::default(),
        };
        let facts = self.triage.read(&evidence).expect("facts");
        Example { evidence, facts }
    }
}
