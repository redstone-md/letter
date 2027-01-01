//! Addresses that belong to a post, not to a person.

use std::sync::LazyLock;

use letter_core::Address;

use super::{demand::plain, expression::Expression, organisation::registrable_or_self};

/// Programs and the people who answer in their name.
static ROLE: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^(?:no-?reply|do-?not-?reply|abuse|support|alert|monitor|noc|admin|root|postmaster|mailer|daemon|notif|system|robot|cron|service|info|billing|security|helpdesk|ticket|status)")
        .expect("constant pattern")
});

/// Desks where one mail of the user says nothing about who writes next.
static DESK: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^(?:sales|office|contact|kontakt|kancelar|podpora|podderzhka|hello|help|team|account|buchhaltung|rechnung|invoice|faktur|fakturace|uctarna|payment|finance|order|objednav|bestell|shop|obchod|booking|reservation|rezervac|recep|hr|jobs|kariera|press|legal|desk|domain|hosting|customer|kunden|klient|zakaznic|zakaznik|member|news|marketing|mail|webmaster|hostmaster)(?:[^a-z].*|s)?@|^(?:kundenservice|kundendienst|customer-?care|customer-?service)")
        .expect("constant pattern")
});

/// Desks that write about the account of a customer. News never comes from one.
static ACCOUNTS: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"^(?:abuse|billing|legal|support|account|invoice|faktur|payment|domain|hosting|regist)",
    )
    .expect("constant pattern")
});

pub(crate) fn keeps_accounts(address: &str) -> bool {
    ACCOUNTS.is_match(address)
}

pub(crate) fn is_role(address: &str) -> bool {
    ROLE.is_match(address)
}

/// A service that writes from a desk, or under the name of its domain: "Folie
/// Morava" at folie-morava.example from any address, and "Library of Oakham" at
/// oakham-books.example unless the address names the writer too.
pub fn is_service(sender: &Address) -> bool {
    /// Shorter names stand in a domain by chance.
    const LEAST: usize = 5;
    let email = plain(&sender.email);
    let Some((local, domain)) = email.rsplit_once('@') else {
        return false;
    };
    let domain = registrable_or_self(domain);
    let label = letters(domain.split('.').next().unwrap_or_default());
    let name = plain(&sender.name);
    let mut words = name
        .split(|it: char| !it.is_alphanumeric())
        .filter(|word| !word.is_empty());
    let is_named_by_word = words
        .clone()
        .any(|word| word.len() >= LEAST && label.contains(word))
        && !words.any(|word| local.contains(word));
    let name = letters(&name);
    let is_named = label.len() >= LEAST
        && name.len() >= LEAST
        && (label.starts_with(&name) || name.starts_with(&label));
    is_desk(&email) || is_named || is_named_by_word
}

fn letters(text: &str) -> String {
    text.chars().filter(|it| it.is_alphanumeric()).collect()
}

/// Also true for every role.
pub(crate) fn is_desk(address: &str) -> bool {
    is_role(address) || DESK.is_match(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_writes_under_the_name_of_its_domain() {
        let is_service = |name: &str, email: &str| {
            is_service(&Address {
                name: name.into(),
                email: email.into(),
            })
        };
        assert!(is_service(
            "Balíkovna Express",
            "zasilky@balikovna-express.example"
        ));
        assert!(is_service(
            "Kestrel Cloud Support",
            "eva@mail.kestrel-cloud.example"
        ));
        assert!(is_service(
            "Městská knihovna Příkladov",
            "knizky@mk-prikladov.example"
        ));
        assert!(is_service("Energie", "zakaznik@horka.example"));
        assert!(!is_service(
            "Bohumil Klikar",
            "klikar@autoservis-klikar.example"
        ));
        assert!(!is_service("Eva Horáková", "eva@horakova.example"));
        assert!(!is_service("Eva Horáková", "eva@kestrel-cloud.example"));
        assert!(!is_service("Jan", "jan@jan.example"));
    }
}
