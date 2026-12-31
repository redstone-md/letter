use letter_accounts::{Registration, SignIn};
use letter_settings::Settings;

/// Ids under which Letter is registered with the providers. They are public:
/// every sign-in shows them in the address of the page.
const MICROSOFT_ID: Option<&str> = option_env!("LETTER_MICROSOFT_CLIENT_ID");
const GOOGLE_ID: Option<&str> = option_env!("LETTER_GOOGLE_CLIENT_ID");
const GOOGLE_SECRET: Option<&str> = option_env!("LETTER_GOOGLE_CLIENT_SECRET");

/// Every id of Google ends like this.
const GOOGLE_ENDING: &str = ".apps.googleusercontent.com";

/// Whether users can sign in without a registration of their own.
pub fn is_built_in(service: SignIn) -> bool {
    !built_in(service).client_id.is_empty()
}

/// The user's own registration, or else the one of this build.
pub fn registration(service: SignIn, settings: &Settings) -> Registration {
    let own = &settings.sign_in;
    let own = match service {
        SignIn::Google => pair(&own.google_client_id, &own.google_client_secret),
        SignIn::Microsoft => pair(&own.microsoft_client_id, ""),
        SignIn::Password => Registration::default(),
    };
    if own.client_id.is_empty() || !is_id_of(service, &own.client_id) {
        built_in(service)
    } else {
        own
    }
}

/// Whether the service can have given out such an id.
pub fn is_id_of(service: SignIn, id: &str) -> bool {
    let name = id.strip_suffix(GOOGLE_ENDING);
    service != SignIn::Google || name.is_some_and(|name| !name.is_empty())
}

/// An id or a secret without what a copy often brings along.
pub fn cleaned(text: &str) -> String {
    let around = |sign: char| sign.is_whitespace() || "\"'`«»“”„‘’".contains(sign);
    let text = text.trim_matches(around);
    let start = text.get(..8).unwrap_or(text).to_lowercase();
    let scheme = ["https://", "http://"]
        .into_iter()
        .find(|scheme| start.starts_with(scheme));
    let text = &text[scheme.map_or(0, str::len)..];
    text.trim_matches(|sign| around(sign) || sign == '/')
        .to_owned()
}

fn built_in(service: SignIn) -> Registration {
    #[cfg(test)]
    if service == SignIn::Google {
        return stand_in::current();
    }
    let known = match service {
        SignIn::Google => pair(
            GOOGLE_ID.unwrap_or_default(),
            GOOGLE_SECRET.unwrap_or_default(),
        ),
        SignIn::Microsoft => pair(MICROSOFT_ID.unwrap_or_default(), ""),
        SignIn::Password => Registration::default(),
    };
    // With a useless one nobody could sign in, not even with a password.
    if is_id_of(service, &known.client_id) {
        known
    } else {
        Registration::default()
    }
}

fn pair(id: &str, secret: &str) -> Registration {
    Registration {
        client_id: cleaned(id),
        client_secret: cleaned(secret),
    }
}

/// A registration of Google as if it were built in, for one test.
#[cfg(test)]
pub mod stand_in {
    use std::cell::RefCell;

    use super::{Registration, pair};

    thread_local! {
        static BUILT_IN: RefCell<Registration> = RefCell::default();
    }

    /// Takes the registration away again.
    pub struct StandIn;

    impl StandIn {
        pub fn new(id: &str) -> Self {
            BUILT_IN.replace(pair(id, "invented"));
            Self
        }
    }

    impl Drop for StandIn {
        fn drop(&mut self) {
            BUILT_IN.take();
        }
    }

    pub(super) fn current() -> Registration {
        BUILT_IN.with_borrow(Clone::clone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_id_is_cleaned() {
        let id = "1-invented.apps.googleusercontent.com";
        for pasted in [
            format!(" https://{id}/ \n"),
            format!("\"HTTP://{id}\""),
            format!("«{id}»"),
            id.to_owned(),
        ] {
            assert_eq!(cleaned(&pasted), id, "{pasted}");
        }
        assert_eq!(cleaned("ключ"), "ключ");
        assert!(is_id_of(SignIn::Google, id));
        assert!(!is_id_of(SignIn::Google, "invented-secret"));
        assert!(!is_id_of(SignIn::Google, GOOGLE_ENDING));

        let mut settings = Settings::default();
        settings.sign_in.google_client_id = format!("https://{id}");
        assert_eq!(registration(SignIn::Google, &settings).client_id, id);
    }
}
