//! How many alerts mail from outside may raise.

use crate::model::alert::{Alert, AlertCause, AlertRequest, AlertSort, AlertState};

/// Alerts about unconfirmed mail for one organisation and day.
const MOST_A_DAY: usize = 5;
/// Alerts of one cause a day about everybody the user does not know. A domain
/// with valid signatures costs less than a stamp.
const MOST_OF_STRANGERS: usize = 5;
/// Alerts a day behind which there is only a guess.
const MOST_GUESSES: usize = 2;
/// Whoever was interrupted so often on a day hears no guess any more.
const MOST_BEFORE_A_GUESS: usize = 5;

/// Keeps a flood of forged or worthless mail from ringing all day, without
/// letting one forged mail use up the alert of the real one. Known senders are
/// not touched by what strangers do.
pub struct AlertLimit;

impl AlertLimit {
    /// Whether the other alerts of the day have a say in this one. Only then do
    /// they have to be read, which are many when spam pours in.
    pub fn concerns(request: &AlertRequest) -> bool {
        request.sort != AlertSort::Digest
            && (request.is_unconfirmed
                || request.is_from_stranger
                || request.cause == AlertCause::Guess)
    }

    /// Whether this request may become an alert of its own. `today` are the
    /// alerts of `AlertBook::unconfirmed_since` for the same party, which
    /// include those of all strangers.
    ///
    /// A mark that is known is always allowed: `AlertBook::request` only
    /// raises the count of its alert.
    pub fn allows(request: &AlertRequest, today: &[Alert]) -> bool {
        request.sort == AlertSort::Digest
            || today.iter().any(|alert| alert.request.mark == request.mark)
            || (Self::exceeded(request, today).is_none()
                && !Self::is_guess_too_many(request, today))
    }

    /// Whether this is a guess on a day that has heard enough. It then waits
    /// for the digest.
    fn is_guess_too_many(request: &AlertRequest, today: &[Alert]) -> bool {
        if request.cause != AlertCause::Guess || request.sort == AlertSort::Digest {
            return false;
        }
        let heard = || today.iter().filter(|alert| is_heard(alert));
        let guesses = heard().filter(|alert| alert.request.cause == AlertCause::Guess);
        guesses.count() >= MOST_GUESSES || heard().count() >= MOST_BEFORE_A_GUESS
    }

    /// The request as it should be written. Above the limit it takes the mark
    /// of a standing alert, so that this one counts it: "6 mails claim to be
    /// Host Nord". One that is still to be shown comes first, then one that
    /// was not opened yet, because nobody looks at an opened one again.
    pub fn fit(request: AlertRequest, today: &[Alert]) -> AlertRequest {
        if Self::allows(&request, today) {
            return request;
        }
        if Self::is_guess_too_many(&request, today) {
            return AlertRequest {
                sort: AlertSort::Digest,
                ..request
            };
        }
        let shown = Self::exceeded(&request, today).unwrap_or_default();
        let standing = shown.into_iter().max_by_key(|alert| {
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

    /// The alerts that used up a limit, the narrower limit first.
    fn exceeded<'a>(request: &AlertRequest, today: &'a [Alert]) -> Option<Vec<&'a Alert>> {
        let of_party = |alert: &AlertRequest| {
            request.is_unconfirmed && alert.is_unconfirmed && alert.party == request.party
        };
        let of_strangers = |alert: &AlertRequest| {
            request.is_from_stranger && alert.is_from_stranger && alert.cause == request.cause
        };
        let full = |limit: usize, counts: &dyn Fn(&AlertRequest) -> bool| {
            let shown = today
                .iter()
                .filter(|alert| is_heard(alert) && counts(&alert.request));
            let shown: Vec<_> = shown.collect();
            (shown.len() >= limit).then_some(shown)
        };
        full(MOST_A_DAY, &of_party).or_else(|| full(MOST_OF_STRANGERS, &of_strangers))
    }
}

/// Shown on its own, or about to be.
fn is_heard(alert: &Alert) -> bool {
    alert.request.sort != AlertSort::Digest && alert.state != AlertState::Dropped
}
