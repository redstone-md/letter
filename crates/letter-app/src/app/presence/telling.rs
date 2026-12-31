//! What a notification says of an alert or a case, before it has words.

use letter_attention::{Alert, AlertCause, Case, Party};

use super::{
    look::{Look, alert_tag, case_tag, snooze},
    plan::{Line, Marks, Occasion, Pace, Said, Signal, Target},
};

/// The note that the first real alert was shown.
pub(super) const FIRST_ALERT: &str = "first-alert";

impl Look {
    pub(super) fn tell_case(&self, case: &Case, occasion: Occasion, pace: Pace) -> Signal {
        let tag = case_tag(case.id);
        Signal {
            said: Said::Case {
                case: Box::new(case.clone()),
                occasion,
                since: None,
            },
            target: Target::Case(case.id),
            pace,
            snooze: Some(snooze(&tag)),
            code: None,
            marks: Marks::default(),
            tag,
        }
    }

    pub(super) fn tell_with_age(&self, alerts: &[&Alert], pace: Pace) -> Signal {
        let mut signal = self.tell(alerts, pace);
        let oldest = alerts.iter().map(|alert| self.since(alert)).min();
        if let Said::Case { since, .. } | Said::Mail { since, .. } | Said::Several { since, .. } =
            &mut signal.said
        {
            *since = oldest;
        }
        signal
    }

    /// One notification for these alerts, whether they are one thing or many.
    pub(super) fn tell(&self, alerts: &[&Alert], pace: Pace) -> Signal {
        let groups = by_case(alerts);
        let mut signal = match groups.as_slice() {
            [group] => self.tell_one(group[0], pace),
            _ => Signal {
                // One of its own, so that it neither swallows another one nor
                // takes it from the screen.
                tag: format!("several/{}", alerts.first().map_or(0, |alert| alert.id.0)),
                said: Said::Several {
                    lines: groups.iter().map(|group| self.line(group[0])).collect(),
                    since: None,
                },
                target: Target::Now,
                pace,
                snooze: None,
                code: None,
                marks: Marks::default(),
            },
        };
        signal.marks.alerts = alerts.iter().map(|alert| alert.id).collect();
        signal.marks.notes.push((FIRST_ALERT.into(), self.now()));
        signal
    }

    fn tell_one(&self, alert: &Alert, pace: Pace) -> Signal {
        if let Some(case) = alert.request.case.and_then(|id| self.case(id)) {
            return self.tell_case(case, Occasion::News, pace);
        }
        let tag = alert_tag(alert);
        let line = self.line(alert);
        let letter = self.letters.get(&alert.request.message);
        let code = letter.and_then(|letter| letter.code.clone());
        let is_code = alert.request.cause == AlertCause::Code;
        Signal {
            said: if is_code {
                Said::Code {
                    who: line.who,
                    until: self.code_until(alert),
                }
            } else {
                Said::Mail {
                    line,
                    since: None,
                    count: alert.count,
                }
            },
            target: Target::Mail(alert.request.message.clone()),
            pace,
            snooze: (!is_code).then(|| snooze(&tag)),
            code,
            marks: Marks::default(),
            tag,
        }
    }

    fn line(&self, alert: &Alert) -> Line {
        let account = Some(alert.request.message.account().clone());
        if let Some(case) = alert.request.case.and_then(|id| self.case(id)) {
            return Line {
                who: case.content.who.clone(),
                title: case.content.title.clone(),
                sentence: None,
                account,
                case: Some(Box::new(case.clone())),
            };
        }
        let letter = self.letters.get(&alert.request.message);
        let (who, title) = letter.map_or_else(
            || (party_name(alert), String::new()),
            |letter| (letter.who.clone(), letter.subject.clone()),
        );
        Line {
            who,
            title,
            sentence: letter.and_then(|letter| letter.sentence.clone()),
            account,
            case: None,
        }
    }
}

/// Alerts of one case are one matter; every other alert is its own.
pub(super) fn by_case<'a>(alerts: &[&'a Alert]) -> Vec<Vec<&'a Alert>> {
    let mut groups: Vec<Vec<&Alert>> = Vec::new();
    for alert in alerts {
        let case = alert.request.case;
        let known = groups
            .iter_mut()
            .find(|group| case.is_some() && group[0].request.case == case);
        match known {
            Some(group) => group.push(alert),
            None => groups.push(vec![alert]),
        }
    }
    groups
}

/// The mail itself is not here; its sender still is known.
fn party_name(alert: &Alert) -> String {
    match &alert.request.party {
        Party::Organisation(id) => id.as_str().to_owned(),
        Party::Person(address) => address.clone(),
    }
}
