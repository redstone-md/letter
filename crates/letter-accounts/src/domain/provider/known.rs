use super::{AppPassword, MailProvider};
use crate::Security::{StartTls, Tls};

const fn provider(
    name: &'static str,
    domains: &'static [&'static str],
    imap: &'static str,
    smtp: &'static str,
) -> MailProvider {
    MailProvider {
        name,
        domains,
        exchanges: &[],
        imap,
        smtp,
        smtp_port: 465,
        smtp_security: Tls,
        app_password: AppPassword::Never,
    }
}

const SEZNAM: MailProvider = MailProvider {
    app_password: AppPassword::WithTwoSteps("https://ucet.seznam.cz/"),
    ..provider(
        "Seznam Email",
        &["seznam.cz", "email.cz", "post.cz", "spoluzaci.cz"],
        "imap.seznam.cz",
        "smtp.seznam.cz",
    )
};

pub(crate) const OUTLOOK: MailProvider = MailProvider {
    smtp_port: 587,
    smtp_security: StartTls,
    ..provider(
        "Outlook.com",
        &[
            "outlook.com",
            "outlook.de",
            "outlook.es",
            "outlook.fr",
            "outlook.it",
            "outlook.cz",
            "hotmail.com",
            "hotmail.co.uk",
            "hotmail.de",
            "hotmail.es",
            "hotmail.fr",
            "hotmail.it",
            "live.com",
            "live.co.uk",
            "live.fr",
            "live.nl",
            "live.ru",
            "msn.com",
        ],
        "outlook.office365.com",
        "smtp-mail.outlook.com",
    )
};

pub(crate) const GMAIL: MailProvider = MailProvider {
    exchanges: &["google.com", "googlemail.com"],
    app_password: AppPassword::Always("https://myaccount.google.com/apppasswords"),
    ..provider(
        "Gmail",
        &["gmail.com", "googlemail.com"],
        "imap.gmail.com",
        "smtp.gmail.com",
    )
};

pub(crate) const MICROSOFT_365: MailProvider = MailProvider {
    name: "Microsoft 365",
    domains: &[],
    exchanges: &["mail.protection.outlook.com", "mx.microsoft"],
    smtp: "smtp.office365.com",
    ..OUTLOOK
};

const YAHOO: MailProvider = MailProvider {
    app_password: AppPassword::Always("https://login.yahoo.com/account/security"),
    ..provider(
        "Yahoo",
        &["yahoo.com", "ymail.com"],
        "imap.mail.yahoo.com",
        "smtp.mail.yahoo.com",
    )
};

/// Exchanges are listed only for providers that also host other domains.
pub(super) const KNOWN_PROVIDERS: &[MailProvider] = &[
    GMAIL,
    OUTLOOK,
    MICROSOFT_365,
    MailProvider {
        exchanges: &["mail.icloud.com"],
        smtp_port: 587,
        smtp_security: StartTls,
        app_password: AppPassword::Always("https://account.apple.com/account/manage"),
        ..provider(
            "iCloud",
            &["icloud.com", "me.com", "mac.com"],
            "imap.mail.me.com",
            "smtp.mail.me.com",
        )
    },
    // Before Seznam, whose domain ends the same way.
    MailProvider {
        name: "Seznam Email Profi",
        domains: &["sreality.cz", "firma.seznam.cz"],
        exchanges: &["emailprofi.seznam.cz"],
        ..SEZNAM
    },
    SEZNAM,
    provider(
        "Centrum.cz",
        &["centrum.cz", "centrum.sk"],
        "imap.centrum.cz",
        "smtp.centrum.cz",
    ),
    provider(
        "Atlas.cz",
        &["atlas.cz"],
        "imap.atlas.cz",
        "smtp.centrum.cz",
    ),
    provider("Volny.cz", &["volny.cz"], "imap.volny.cz", "smtp.volny.cz"),
    YAHOO,
    MailProvider {
        name: "AOL",
        domains: &["aol.com"],
        imap: "imap.aol.com",
        smtp: "smtp.aol.com",
        app_password: AppPassword::Always("https://login.aol.com/account/security"),
        ..YAHOO
    },
    MailProvider {
        exchanges: &["messagingengine.com"],
        app_password: AppPassword::Always("https://app.fastmail.com/settings/security"),
        ..provider(
            "Fastmail",
            &["fastmail.com", "fastmail.fm"],
            "imap.fastmail.com",
            "smtp.fastmail.com",
        )
    },
    MailProvider {
        exchanges: &["mx.yandex.net", "mx.yandex.ru"],
        app_password: AppPassword::Always("https://id.yandex.ru/security/app-passwords"),
        ..provider(
            "Yandex",
            &["yandex.ru", "yandex.com", "ya.ru"],
            "imap.yandex.com",
            "smtp.yandex.com",
        )
    },
    MailProvider {
        exchanges: &["emx.mail.ru"],
        app_password: AppPassword::Always("https://account.mail.ru/user/2-step-auth/passwords"),
        ..provider(
            "Mail.ru",
            &["mail.ru", "inbox.ru", "list.ru", "bk.ru", "internet.ru"],
            "imap.mail.ru",
            "smtp.mail.ru",
        )
    },
    provider(
        "GMX",
        &["gmx.de", "gmx.net", "gmx.at", "gmx.ch"],
        "imap.gmx.net",
        "mail.gmx.net",
    ),
    provider("GMX", &["gmx.com"], "imap.gmx.com", "mail.gmx.com"),
    provider("WEB.DE", &["web.de"], "imap.web.de", "smtp.web.de"),
    provider(
        "T-Online",
        &["t-online.de"],
        "secureimap.t-online.de",
        "securesmtp.t-online.de",
    ),
    provider("o2.pl", &["o2.pl"], "poczta.o2.pl", "poczta.o2.pl"),
    provider(
        "Onet",
        &["onet.pl"],
        "imap.poczta.onet.pl",
        "smtp.poczta.onet.pl",
    ),
    provider("Posteo", &["posteo.de"], "posteo.de", "posteo.de"),
    provider(
        "Libero",
        &["libero.it"],
        "imapmail.libero.it",
        "smtp.libero.it",
    ),
];
