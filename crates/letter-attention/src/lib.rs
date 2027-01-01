//! Attention: which mail needs the user, and why.
//!
//! Rules only. This crate reads no file, no database and no network; whatever
//! it has to remember goes through the traits in `ports`, which `letter-work`
//! implements. It does not know `letter-mail`: the program hands it `Evidence`.
//!
//! The order of the work, which the program follows for every message:
//!
//! ```text
//! Evidence --LanguageRules + SenderRules + History--> Facts
//! Facts + Ledger ------------------------------------> Placement
//! ```

mod application;
mod domain;
mod model;
mod ports;

pub use application::{
    incident_watch::{BrokenPattern, IncidentWatch},
    quiet_preview::QuietPreview,
    triage::Triage,
};
pub use domain::{
    DateOrder, Head, Heard, Mistake, Packs, PacksError, Trust, WordRules,
    alert_limit::AlertLimit,
    amount::first_amount,
    answer_wait::{USUAL_WAIT, morning_after, wait_after_sending},
    organisation::registrable_or_self,
    place::{
        code::{OneTimeCode, one_time_code},
        confirming::confirming_link,
    },
    readable::readable,
    rest,
    role::is_service,
    second_opinion::{DamagedNumbers, SmallReader, sentences_seen},
    sender::{SenderCheck, last_hop},
};
pub use letter_core::{AccountId, Address, ContentMark, MailKind, MessageKey, Place, PortError};
pub use model::{
    alert::{Alert, AlertCause, AlertId, AlertRequest, AlertSort, AlertState},
    approval::{Approval, ApprovalId, ApprovedPart, ApprovedText, GateAnswer, NewApproval, Proven},
    case::{Case, CaseChange, CaseDraft, CaseId, CaseState, CaseUpdate, ClosedBy},
    deadline::{AnswerWay, Deadline, DeadlineBasis, Quote},
    decision::{Act, DecidedBy, Decision, DecisionId, NewDecision, Target},
    evidence::{Evidence, FoundIn, Receiver, SentMail, SpamOpinion, Thread},
    facts::{Facts, SenderFacts, TextFacts},
    figure::{Figure, FoundFigure},
    finding::{AutomaticAnswer, Finding, Loss, What},
    history::{Observation, Recorded, SenderHistory, TextHistory},
    incident::{Broken, Incident, Raised, ServiceState, StateEvent, StateNotice, Stream, Topic},
    language::Language,
    look::Look,
    parties::{ObjectKind, Organisation, OrganisationId, OwnObject, Party},
    placement::{Placement, UnclearGroup},
    proposal::{Example, Hindrance, ProposedSentence, ProposedText, QuietProposal, StaysVisible},
    reason::{Reason, ReasonValue, Rule},
    records::{GROUP, REASON, StoredAnalysis, read_records, write_records},
    returns::{NewReturn, Return, ReturnId, ReturnItem},
    sender::{Proof, Relation, Standing},
    spam::{Offer, SpamSign},
    text::{TextKey, TextPrint, Unit},
};
pub use ports::{
    alerts::AlertBook,
    approvals::Approvals,
    history::History,
    incidents::Incidents,
    kept::{KeptCopies, KeptCopy},
    ledger::Ledger,
    returns::Returns,
    rules::{LanguageRules, SenderRules},
    run_log::RunLog,
    second_opinion::SecondOpinion,
    signals::SignalLog,
};
