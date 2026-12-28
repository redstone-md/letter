//! Mail that cannot be examined at the first try.

use letter_attention::PortError;
use letter_mail::{AnalysisRecord, Intake, Origin, PendingMessage, Placer};

use super::*;

/// A work store without room, behind the real way of a message.
struct Full(Arc<dyn Intake>);

impl Intake for Full {
    fn rule_version(&self) -> u32 {
        self.0.rule_version()
    }

    fn pending(&self, _: &PendingMessage, _: Origin) -> Result<AnalysisRecord, PortError> {
        Err(PortError::unavailable("no room"))
    }

    fn stalled(&self, id: MessageId, reason: &(dyn std::error::Error + 'static)) {
        self.0.stalled(id, reason);
    }
}

#[tokio::test(start_paused = true)]
async fn mail_that_failed_is_examined_within_seconds() {
    // The bench has a runtime of its own, which must not end inside of one.
    let bench = std::mem::ManuallyDrop::new(Bench::new());
    let desk = bench.start();
    let before = bench.alerts();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    let placer = Placer::new(bench.store.clone(), Arc::new(Full(desk.intake())));
    let place = placer.place(ticket, Origin::New).expect("a place");
    assert_eq!(place, Place::Unclear);

    let start = tokio::time::Instant::now();
    desk.intake.stalled.wait().await;
    assert_eq!(start.elapsed().as_secs(), 10);
    assert!(desk.try_again().expect("tried"));

    assert_eq!(bench.place(ticket), Place::NeedsMe);
    assert_eq!(bench.alerts(), before + 1);
}
