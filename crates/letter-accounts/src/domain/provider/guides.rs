//! How each service gives out its app passwords, and what is wrong when it
//! refuses one. The facts are from the help page that every guide names.

/// What a service asks of somebody who connects a mailbox.
#[derive(Debug, PartialEq, Eq)]
pub struct SignInGuide {
    /// The way to the password, in order.
    pub steps: &'static [GuideStep],
    /// What to look at after a refused login, the likeliest first. Keys of
    /// texts.
    pub checks: &'static [&'static str],
    /// The page of the service that explains it.
    pub help: &'static str,
}

/// One thing to do.
#[derive(Debug, PartialEq, Eq)]
pub struct GuideStep {
    /// The key of its text.
    pub text: &'static str,
    /// Where it is done, when that is a page.
    pub link: Option<&'static str>,
}

const fn step(text: &'static str) -> GuideStep {
    GuideStep { text, link: None }
}

const fn step_at(text: &'static str, link: &'static str) -> GuideStep {
    GuideStep {
        text,
        link: Some(link),
    }
}

pub(super) const ICLOUD: SignInGuide = SignInGuide {
    steps: &[
        step_at(
            "service.icloud.step.account",
            "https://account.apple.com/account/manage",
        ),
        step("service.icloud.step.open"),
        step("service.icloud.step.create"),
        step("service.icloud.step.paste"),
    ],
    checks: &[
        "service.icloud.check.app_password",
        "service.icloud.check.two_factor",
        "service.icloud.check.mailbox",
        "service.icloud.check.address",
    ],
    help: "https://support.apple.com/102654",
};

pub(super) const GMAIL: SignInGuide = SignInGuide {
    steps: &[
        step_at(
            "service.gmail.step.two_factor",
            "https://myaccount.google.com/signinoptions/twosv",
        ),
        step_at(
            "service.gmail.step.open",
            "https://myaccount.google.com/apppasswords",
        ),
        step("service.gmail.step.create"),
        step("service.gmail.step.paste"),
    ],
    checks: &[
        "service.gmail.check.app_password",
        "service.gmail.check.two_factor",
        "service.gmail.check.changed",
        "service.gmail.check.work",
    ],
    help: "https://support.google.com/accounts/answer/185833",
};

pub(super) const YANDEX: SignInGuide = SignInGuide {
    steps: &[
        step_at(
            "service.yandex.step.imap",
            "https://mail.yandex.ru/#setup/client",
        ),
        step_at(
            "service.yandex.step.open",
            "https://id.yandex.ru/security/app-passwords",
        ),
        step("service.yandex.step.create"),
        step("service.yandex.step.paste"),
    ],
    checks: &[
        "service.yandex.check.imap",
        "service.yandex.check.app_password",
        "service.yandex.check.wait",
    ],
    help: "https://yandex.ru/support/yandex-360/customers/mail/ru/mail-clients/others",
};

pub(super) const MAIL_RU: SignInGuide = SignInGuide {
    steps: &[
        step_at("service.mail_ru.step.phone", "https://id.mail.ru/contacts"),
        step_at(
            "service.mail_ru.step.open",
            "https://account.mail.ru/user/2-step-auth/passwords",
        ),
        step("service.mail_ru.step.create"),
        step("service.mail_ru.step.access"),
        step("service.mail_ru.step.paste"),
    ],
    checks: &[
        "service.mail_ru.check.app_password",
        "service.mail_ru.check.access",
        "service.mail_ru.check.plan",
    ],
    help: "https://help.mail.ru/mail/mailer/password/",
};

pub(super) const SEZNAM: SignInGuide = SignInGuide {
    steps: &[
        step("service.seznam.step.need"),
        step_at("service.seznam.step.open", "https://ucet.seznam.cz/"),
        step("service.seznam.step.set"),
        step("service.seznam.step.paste"),
    ],
    checks: &[
        "service.seznam.check.two_factor",
        "service.seznam.check.password",
        "service.seznam.check.address",
    ],
    help: "https://o-seznam.cz/napoveda/ucet/en/dvoufazove-overeni/postovni-programy/",
};

pub(super) const YAHOO: SignInGuide = SignInGuide {
    steps: &[
        step_at(
            "service.yahoo.step.open",
            "https://login.yahoo.com/account/security",
        ),
        step("service.yahoo.step.create"),
        step("service.yahoo.step.paste"),
    ],
    checks: &[
        "service.yahoo.check.app_password",
        "service.yahoo.check.missing",
    ],
    help: "https://help.yahoo.com/kb/SLN15241.html",
};

pub(super) const AOL: SignInGuide = SignInGuide {
    steps: &[
        step_at(
            "service.yahoo.step.open",
            "https://login.aol.com/account/security",
        ),
        step("service.yahoo.step.create"),
        step("service.yahoo.step.paste"),
    ],
    checks: &[
        "service.yahoo.check.app_password",
        "service.yahoo.check.missing",
    ],
    help: "https://help.aol.com/articles/create-and-manage-app-password",
};

pub(super) const FASTMAIL: SignInGuide = SignInGuide {
    steps: &[
        step_at(
            "service.fastmail.step.open",
            "https://app.fastmail.com/settings/security",
        ),
        step("service.fastmail.step.create"),
        step("service.fastmail.step.access"),
        step("service.fastmail.step.paste"),
    ],
    checks: &[
        "service.fastmail.check.app_password",
        "service.fastmail.check.plan",
    ],
    help: "https://www.fastmail.com/help/articles/360058752854",
};
