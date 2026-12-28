use letter_accounts::{Registration, SignIn};
use letter_settings::Settings;

/// Ids under which Letter is registered with the providers. They are public:
/// every sign-in shows them in the address of the page.
const MICROSOFT_ID: Option<&str> = option_env!("LETTER_MICROSOFT_CLIENT_ID");
const GOOGLE_ID: Option<&str> = option_env!("LETTER_GOOGLE_CLIENT_ID");
const GOOGLE_SECRET: Option<&str> = option_env!("LETTER_GOOGLE_CLIENT_SECRET");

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
    if own.client_id.is_empty() {
        built_in(service)
    } else {
        own
    }
}

fn built_in(service: SignIn) -> Registration {
    match service {
        SignIn::Google => pair(
            GOOGLE_ID.unwrap_or_default(),
            GOOGLE_SECRET.unwrap_or_default(),
        ),
        SignIn::Microsoft => pair(MICROSOFT_ID.unwrap_or_default(), ""),
        SignIn::Password => Registration::default(),
    }
}

fn pair(id: &str, secret: &str) -> Registration {
    Registration {
        client_id: id.trim().to_owned(),
        client_secret: secret.trim().to_owned(),
    }
}
