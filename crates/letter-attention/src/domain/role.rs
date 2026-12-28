//! Addresses that belong to a post, not to a person.

use std::sync::LazyLock;

use regex::Regex;

/// Programs and the people who answer in their name.
static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:no-?reply|do-?not-?reply|abuse|support|alert|monitor|noc|admin|root|postmaster|mailer|daemon|notif|system|robot|cron|service|info|billing|security|helpdesk|ticket|status)")
        .expect("constant pattern")
});

/// Desks where one mail of the user says nothing about who writes next.
static DESK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:sales|office|contact|kontakt|kancelar|podpora|podderzhka|hello|help|team|account|buchhaltung|rechnung|invoice|faktur|fakturace|uctarna|payment|finance|order|objednav|bestell|shop|obchod|booking|reservation|rezervac|recep|hr|jobs|kariera|press|legal|desk|domain|hosting|customer|kunden|klient|zakaznic|zakaznik|member|news|marketing|mail|webmaster|hostmaster)(?:[^a-z].*|s)?@|^(?:kundenservice|kundendienst|customer-?care|customer-?service)")
        .expect("constant pattern")
});

pub(crate) fn is_role(address: &str) -> bool {
    ROLE.is_match(address)
}

/// Also true for every role.
pub(crate) fn is_desk(address: &str) -> bool {
    is_role(address) || DESK.is_match(address)
}
