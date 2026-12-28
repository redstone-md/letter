//! How many alerts unconfirmed mail may raise.

use crate::model::alert::{Alert, AlertRequest, AlertSort, AlertState};

/// Alerts about unconfirmed mail for one organisation and day.
const MOST_A_DAY: usize = 5;

/// Keeps a flood of forged mail from ringing all day, without letting one
/// forged mail use up the alert of the real one.
pub struct AlertLimit;

impl AlertLimit {
    /// Whether this request may become an alert of its own. `today` are the
    /// alerts of `AlertBook::unconfirmed_since` for the same party.
    ///
    /// A mark that is known is always allowed: `AlertBook::request` only
    /// raises the count of its alert.
    pub fn allows(request: &AlertRequest, today: &[Alert]) -> bool {
        !request.is_unconfirmed
            || request.sort == AlertSort::Digest
            || today.iter().any(|alert| alert.request.mark == request.mark)
            || Self::shown(request, today).count() < MOST_A_DAY
    }

    /// The request as it should be written. Above the limit it takes the mark
    /// of a standing alert, so that this one counts it: "6 mails claim to be
    /// Host Nord". One that is still to be shown comes first, then one that
    /// was not opened yet, because nobody looks at an opened one again.
    pub fn fit(request: AlertRequest, today: &[Alert]) -> AlertRequest {
        if Self::allows(&request, today) {
            return request;
        }
        let standing = Self::shown(&request, today).max_by_key(|alert| {
            let urgency = match alert.state {
                AlertState::Due => 2,
                AlertState::Posted => 1,
                AlertState::Opened | AlertState::Dropped => 0,
            };
            (urgency, alert.requested_at)
        });
        match standing {
            Some(alert) => AlertRequest {
                mark: alert.request.mark.clone(),
                ..request
            },
            None => request,
        }
    }

    /// Alerts that reached or will reach the user as such.
    fn shown<'a>(request: &'a AlertRequest, today: &'a [Alert]) -> impl Iterator<Item = &'a Alert> {
        today.iter().filter(|alert| {
            alert.request.is_unconfirmed
                && alert.request.party == request.party
                && alert.request.sort != AlertSort::Digest
                && alert.state != AlertState::Dropped
        })
    }
}
