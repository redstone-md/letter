//! One-time codes, which are worth nothing in the next digest.

use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};

/// "Your sign-in code is 482913", "Код подтверждения: 4829": the number stands
/// directly behind the words that name it.
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"(?:{AUTH}(?:[\s-]+[\w-]+){{0,3}}?[\s-]+{CODE}|{CODE}[\s-]+(?:[\w-]+[\s-]+){{0,2}}?{AUTH}|(?:^|[.!?\n]\s*|\b(?:your|ваш|твій|твой|váš|tvůj)\s+){CODE}|\botp|\bpasscode|\bone-time password)(?:[\s-]+[\w-]+){{0,3}}?\s*(?:is|je|це|это|[:—–-])?\s*[*]*{NUMBER}"
    ))
});

/// "482913 is your verification code".
static LEADING: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"{NUMBER}[*]*\s*(?:is|je|це|это|[—–-])\s*(?:your|the|ваш|твій|твой|váš|tvůj)?\s*(?:[\w-]+\s+){{0,3}}?(?:{CODE}|otp|passcode)\b"
    ))
});

/// What makes a code one for signing in or confirming.
const AUTH: &str = r"\b(?:one-time|verification|security|login|log-in|sign-?in|authentication|confirmation|access|jednorázov\w*|ověřovací\w*|přihlašovací\w*|bezpečnostní\w*|potvrzovací\w*|одноразов\w*|подтвержден\w*|безопасност\w*|вход\w*|доступ\w*|проверочн\w*|авторизаци\w*|підтвердженн\w*|безпек\w*|вхід|входу|перевірочн\w*)";
const CODE: &str = r"\b(?:code|kód|kod|код)";
const NUMBER: &str = r"\b(?P<number>\d{4,8}|\d{3}[ -]\d{3})\b";

/// The number is a price, an amount or something else that is counted.
pub(super) static COUNTED: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"^(?:[.,]\d|\s*(?:%|€|\$|£|₽|₴|kč|czk|eur|usd|gbp|руб|rub|грн|uah|zł|pln|bod|бал|point))",
    )
});

/// Codes that belong to a parcel, an article or a place.
pub(super) static OTHER_CODE: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"\b(?:postal|post|zip|order|product|item|article|promo\w*|discount|voucher|coupon|area|country|error|bank|sort|vat|tax|zboží|výrobk\w*|objednávk\w*|slevov\w*|psč|poštovn\w*|chyb\w*|товар\w*|заказ\w*|замовленн\w*|промо\w*|скидк\w*|знижк\w*|почтов\w*|поштов\w*|ошибк\w*|помилк\w*|кодекс\w*|налогов\w*|податков\w*)\b",
    )
});

/// Every thread that judges mail keeps the states of each pattern, and these
/// have many. Beyond this size they are found anew.
const STATES: usize = 256 * 1024;

pub(super) fn compile(pattern: &str) -> Regex {
    let pattern = format!("(?i){pattern}");
    let mut builder = RegexBuilder::new(&pattern);
    builder.dfa_size_limit(STATES);
    builder.build().expect("constant pattern")
}

/// Most mail holds no such number and needs no closer look.
fn has_number(text: &str) -> bool {
    let mut digits = 0;
    text.chars().any(|letter| {
        digits = if letter.is_numeric() { digits + 1 } else { 0 };
        digits == 3
    })
}

/// Whether the text brings a code to sign in or confirm with.
pub(super) fn stands_in(text: &str) -> bool {
    one_time_code(text).is_some()
}

/// The code to sign in or confirm with that a text brings, as it is written
/// there.
pub fn one_time_code(text: &str) -> Option<&str> {
    if !has_number(text) {
        return None;
    }
    [&*NAMED, &*LEADING].into_iter().find_map(|pattern| {
        pattern.captures_iter(text).find_map(|found| {
            let (whole, number) = (found.get(0)?, found.name("number")?);
            let is_code = !OTHER_CODE.is_match(whole.as_str())
                && !COUNTED.is_match(&text[number.end()..])
                && (!is_year(number.as_str()) || AUTHORISES.is_match(whole.as_str()));
            is_code.then_some(number.as_str())
        })
    })
}

static AUTHORISES: LazyLock<Regex> = LazyLock::new(|| compile(AUTH));

pub(super) fn is_year(number: &str) -> bool {
    number.len() == 4 && (number.starts_with("19") || number.starts_with("20"))
}

/// Builds the patterns, which takes longer than reading a mail.
pub(crate) fn prepare() {
    for pattern in [&NAMED, &LEADING, &COUNTED, &OTHER_CODE, &AUTHORISES] {
        LazyLock::force(pattern);
    }
}
