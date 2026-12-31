//! What a service tells everybody it serves: new terms, a sign-in, the end of a
//! free plan. None of it is hidden, and only some of it waits for the user.

use letter_attention::{CaseState, Place};

use crate::{
    TODAY, knows,
    letters::Letter,
    world::{Mailbox, hour},
};

const SERVICE: &str = "hello@orchard-cloud.example";

/// Where the mail stands, and the hours from its arrival to the date of its
/// case.
fn placed(subject: &str, text: &str) -> (Place, Option<i64>) {
    let mailbox = Mailbox::new(true);
    knows(&mailbox, SERVICE);
    let letter = Letter::new(SERVICE, hour(TODAY), subject, text);
    let place = mailbox.deliver(&letter).place;
    let case = mailbox.open_cases().pop();
    assert_eq!(place == Place::NeedsMe, case.is_some(), "{text}");
    let due = case.and_then(|case| {
        assert_eq!(case.state, CaseState::NeedsMe);
        case.content.due?.at
    });
    (place, due.map(|due| (due - hour(TODAY)).num_hours()))
}

#[test]
fn new_terms_are_in_sight_and_wait_for_nobody() {
    for text in [
        "We are updating our Terms of Service. The new terms are effective March 7 2027. \
         If you do not agree with the changes, please stop using the service.",
        "We are making changes to our Privacy Policy, effective March 7 2027. Please review it.",
        "Please review our updated terms, which take effect March 7 2027.",
    ] {
        assert_eq!(placed("Our terms", text), (Place::Unclear, None), "{text}");
    }
}

/// The same frame with something to lose or to pay.
#[test]
fn new_terms_with_a_loss_a_demand_or_a_price_keep_their_date() {
    for text in [
        "Our terms are changing, effective March 7 2027. Please review them. \
         The price of your plan rises by 10 EUR.",
        "We are changing our terms, effective March 7 2027. Please review them. \
         Free accounts will be closed.",
        "You must accept the new terms by March 7 2027.",
        "Our new terms take effect on March 20 2027. Please confirm your address by March 7 2027.",
        "Please move your files before the new policy takes effect on March 7 2027.",
        "Please review our new terms, which take effect March 7 2027. You will pay $5 more.",
        "If you do not accept the new rent, please write to us before March 7 2027.",
    ] {
        let (place, due) = placed("Our terms", text);
        assert_eq!(place, Place::NeedsMe, "{text}");
        assert!(due.is_some(), "{text}");
    }
}

#[test]
fn a_sign_in_that_may_be_your_own_is_in_sight_without_a_case() {
    for text in [
        "New sign-in on Windows. If you don't recognize this activity, please reset your \
         password immediately.",
        "New sign-in from Oakham. If this was you, there is nothing to do. If not, change your \
         password immediately.",
        "New sign-in. If this was you, ignore this mail. Otherwise change your password at once.",
    ] {
        assert_eq!(
            placed("New sign-in", text),
            (Place::Unclear, None),
            "{text}"
        );
    }
}

#[test]
fn a_stolen_account_is_a_case_whatever_the_rest_says() {
    for text in [
        "Somebody else signed in with your password. Change it immediately.",
        "We blocked a sign-in with your password. Your account has been locked. \
         If this was you, ignore this mail. Otherwise change your password at once.",
        "Suspicious sign-in from Oakham. If you don't recognize this activity, reset your password \
         immediately.",
        "New sign-in, and your recovery address was changed. If you don't recognize this \
         activity, reset your password immediately.",
        "New sign-in. If this was not you, your account may be locked within 24 hours.",
        "New login from an unknown device. If this was not you, reset your password immediately.",
        "New login. 900 EUR went to Peru. If this was not you, reset your password immediately.",
        "Your password was changed. If you did not do this, contact us immediately.",
    ] {
        assert_eq!(placed("Your account", text).0, Place::NeedsMe, "{text}");
    }
}

/// Nobody knows yet whether it was the user, so nothing is overdue on arrival.
#[test]
fn what_only_a_stranger_would_have_to_answer_has_no_hour() {
    for text in [
        "A key was added. If you did not add it, remove it immediately and change your password.",
        "An app password was created.\n\nNot you? Change your password immediately.",
        "Ein App-Passwort wurde erstellt. Wenn Sie das nicht waren, ändern Sie sofort Ihr Passwort.",
        "Создан пароль приложения. Если это были не вы, немедленно смените пароль.",
    ] {
        assert_eq!(
            placed("Your account", text),
            (Place::NeedsMe, None),
            "{text}"
        );
    }
    let (_, due) = placed("Your account", "Pay the open invoice immediately.");
    assert_eq!(due, Some(0));
}

/// "At least 30 days after this notice" is counted from the mail.
#[test]
fn granted_days_count_and_not_the_day_of_the_change() {
    const GRANT: &str = "You have at least 30 full days after this notice to keep them.";
    for start in [
        "Starting today, new free buckets are no longer available.",
        "Effective immediately, free buckets are discontinued. Your buckets will be deleted.",
        "Free buckets are being retired today. Your buckets will be deleted.",
        "Your buckets will be deleted.",
    ] {
        let (_, due) = placed("Free buckets", &format!("{start} {GRANT}"));
        assert_eq!(due, Some(30 * 24), "{start}");
    }
    for sooner in [
        "Your server was suspended today.",
        "Your buckets will be deleted. Pay the open invoice immediately.",
        "Your buckets will be deleted. Reply within 3 days.",
    ] {
        let (_, due) = placed("Free buckets", &format!("{sooner} {GRANT}"));
        assert!(due.is_some_and(|hours| hours <= 72), "{sooner}: {due:?}");
    }
}

/// "Shop" alone is something else than an account, and in a name it is not.
#[test]
fn a_project_may_be_called_like_any_other_thing() {
    for name in ["birch-shop", "budget-app", "\"menu-bot\""] {
        let text = format!("Your project {name} will be paused in 3 days.");
        assert_eq!(
            placed("Your project", &text),
            (Place::NeedsMe, Some(72)),
            "{name}"
        );
    }
}
