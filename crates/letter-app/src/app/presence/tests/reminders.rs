use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{CaseDraft, DeadlineBasis};

use super::support::{Computer, at, due, ticket};
use crate::app::presence::{
    look::{case_tag, snooze},
    plan::{Occasion, Said, Signal},
};

/// Every notification of one case, looked for every minute.
fn reminders(computer: &mut Computer, from: &str, to: &str) -> Vec<(DateTime<Utc>, Signal)> {
    let mut now = at(from);
    let mut told = Vec::new();
    while now <= at(to) {
        told.extend(computer.tell(now).into_iter().map(|signal| (now, signal)));
        now += TimeDelta::minutes(1);
    }
    told
}

fn times(told: &[(DateTime<Utc>, Signal)]) -> Vec<DateTime<Utc>> {
    told.iter().map(|(at, _)| *at).collect()
}

fn with_case(draft: CaseDraft) -> Computer {
    let computer = Computer::new();
    computer.open_case(1, at("2 09:00"), draft);
    computer
}

#[test]
fn a_case_is_reminded_at_half_and_at_85_percent_of_its_time() {
    let mut computer = with_case(ticket(due(at("2 19:00"), DeadlineBasis::On)));
    let told = reminders(&mut computer, "2 09:00", "2 21:00");
    assert_eq!(times(&told), [at("2 14:00"), at("2 17:30")]);
}

#[test]
fn a_reminder_inside_the_night_comes_before_it() {
    // Half of the time is over at 03:00.
    let mut computer = with_case(ticket(due(at("3 21:00"), DeadlineBasis::On)));
    let told = reminders(&mut computer, "2 09:00", "3 08:30");
    assert_eq!(times(&told), [at("2 21:59")]);
}

#[test]
fn a_whole_day_is_reminded_before_the_end_of_work() {
    let mut computer = with_case(ticket(due(at("2 23:59"), DeadlineBasis::By)));
    let told = reminders(&mut computer, "2 09:00", "2 21:50");
    assert_eq!(told.len(), 2);
    assert!(told[1].0 < at("2 18:00"), "the working day ends at 18:00");
}

#[test]
fn a_loss_without_a_date_is_reminded_once_as_letters_own_idea() {
    let mut computer = with_case(ticket(None));
    let told = reminders(&mut computer, "2 09:00", "2 21:00");
    assert_eq!(times(&told), [at("2 13:00")]);
    let Said::Case { occasion, .. } = &told[0].1.said else {
        panic!("a case is told");
    };
    assert_eq!(*occasion, Occasion::OwnReminder);
}

#[test]
fn a_reminder_missed_while_letter_was_closed_comes_once_at_the_start() {
    let mut computer = with_case(ticket(due(at("2 19:00"), DeadlineBasis::On)));
    computer.tell(at("2 09:00"));
    computer.restart(at("2 18:00"));
    let told = reminders(&mut computer, "2 18:00", "2 21:00");
    assert_eq!(times(&told), [at("2 18:00")]);
}

#[test]
fn in_one_hour_means_in_one_hour_even_after_a_restart() {
    let mut computer = Computer::new();
    // Half of the time is over at 10:00, in the hour the user asked for.
    let case = computer.receive(1, at("2 09:00"), due(at("2 11:00"), DeadlineBasis::On));
    let note = snooze(&case_tag(case));
    computer.tell(at("2 09:00"));
    letter_attention::SignalLog::note(&computer.work, &[(note, at("2 10:05"))]).expect("written");
    computer.restart(at("2 09:30"));
    let told = reminders(&mut computer, "2 09:30", "2 10:30");
    assert_eq!(times(&told), [at("2 10:05")]);
}

#[test]
fn a_night_never_makes_one_reminder_of_two() {
    // Half of the time is over at 23:00 and 85 % at 03:12.
    let mut computer = with_case(ticket(due(at("3 05:00"), DeadlineBasis::On)));
    let told = reminders(&mut computer, "2 17:00", "3 02:00");
    assert_eq!(times(&told), [at("2 19:30"), at("2 21:59")]);
}

/// The battery of a clock is empty, and the next year stands on it for an hour.
#[test]
fn a_clock_that_was_far_ahead_silences_nothing() {
    let mut computer = with_case(ticket(due(at("2 19:00"), DeadlineBasis::On)));
    computer.tell(at("2 09:00"));
    let next_year = at("2 10:00") + TimeDelta::days(365);
    computer.tell(next_year);
    computer.tell(next_year + TimeDelta::minutes(1));

    let told = reminders(&mut computer, "2 10:05", "2 21:00");
    assert_eq!(told.len(), 2, "{:?}", times(&told));
}

#[test]
fn many_cases_with_one_moment_are_one_reminder_and_old_losses_none() {
    let mut computer = Computer::new();
    for number in 0..40 {
        computer.open_case(number, at("2 08:50"), ticket(None));
    }
    for number in 40..60 {
        computer.open_case(number, at("2 08:50") - TimeDelta::days(90), ticket(None));
    }
    let told = reminders(&mut computer, "2 09:00", "2 21:00");
    assert_eq!(times(&told), [at("2 13:00")]);
    let Said::Several { lines, .. } = &told[0].1.said else {
        panic!("many are told together");
    };
    assert_eq!(lines.len(), 40);
}
