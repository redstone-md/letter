use letter_accounts::{Registration, Registrations, SignIn};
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

/// The registration of this build, or else the user's own.
pub fn registration(service: SignIn, settings: &Settings) -> Registration {
    registrations(service, settings).current
}

/// The same with the user's own from before Letter had one. Nobody can correct
/// that one any more, so it only renews what it has opened.
pub fn registrations(service: SignIn, settings: &Settings) -> Registrations {
    let own = &settings.sign_in;
    let own = match service {
        SignIn::Google => pair(&own.google_client_id, &own.google_client_secret),
        SignIn::Microsoft => pair(&own.microsoft_client_id, ""),
        SignIn::Password => Registration::default(),
    };
    if is_built_in(service) {
        let current = built_in(service);
        let earlier = (is_whole(service, &own) && own != current).then_some(own);
        Registrations { current, earlier }
    } else if is_id_of(service, &own.client_id) {
        own.into()
    } else {
        Registrations::default()
    }
}

/// Whether somebody can sign in with it: Google wants the secret as well.
fn is_whole(service: SignIn, it: &Registration) -> bool {
    let has_secret = service != SignIn::Google || !it.client_secret.is_empty();
    !it.client_id.is_empty() && has_secret && is_id_of(service, &it.client_id)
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
        return whole(service, stand_in::current());
    }
    let known = match service {
        SignIn::Google => pair(
            GOOGLE_ID.unwrap_or_default(),
            GOOGLE_SECRET.unwrap_or_default(),
        ),
        SignIn::Microsoft => pair(MICROSOFT_ID.unwrap_or_default(), ""),
        SignIn::Password => Registration::default(),
    };
    whole(service, known)
}

/// With a useless one nobody could sign in, not even with a password.
fn whole(service: SignIn, known: Registration) -> Registration {
    if is_whole(service, &known) {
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
            Self::with_secret(id, "invented")
        }

        pub fn with_secret(id: &str, secret: &str) -> Self {
            BUILT_IN.replace(pair(id, secret));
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

    #[test]
    fn a_registration_is_built_in_with_its_secret_only() {
        let id = "1-invented.apps.googleusercontent.com";
        for (id, secret, is_whole) in [
            (id, "invented", true),
            (id, " \n", false),
            ("", "invented", false),
            ("invented", "invented", false),
        ] {
            let _built_in = stand_in::StandIn::with_secret(id, secret);
            assert_eq!(is_built_in(SignIn::Google), is_whole, "{id} {secret:?}");
        }
    }

    #[test]
    fn an_own_registration_only_renews_beside_a_built_in_one() {
        let _built_in = stand_in::StandIn::new("1-invented.apps.googleusercontent.com");
        let mut settings = Settings::default();
        let own = &mut settings.sign_in;
        own.google_client_id = "https://2-own.apps.googleusercontent.com".into();
        let known = registrations(SignIn::Google, &settings);
        assert!(known.current.client_id.starts_with("1-"));
        // Without its secret it opened nothing.
        assert_eq!(known.earlier, None);

        settings.sign_in.google_client_secret = "own".into();
        let known = registrations(SignIn::Google, &settings);
        assert!(known.current.client_id.starts_with("1-"));
        let earlier = known.earlier.expect("the own one");
        assert!(earlier.client_id.starts_with("2-"));
    }
}
