//! What a report about a returned mail may show before its sender is proven.

use letter_core::DeliveryFailure;

/// Longer addresses do not exist.
const LONGEST_ADDRESS: usize = 254;

/// The code and the recipient, and nothing somebody could have written freely.
pub(super) fn summary(failure: &DeliveryFailure) -> String {
    let status = Some(failure.status.trim()).filter(|status| is_status(status));
    let recipient = failure.recipient.as_deref().map(str::trim);
    let recipient = recipient.filter(|address| is_address(address));
    let parts: Vec<&str> = [status, recipient].into_iter().flatten().collect();
    parts.join(" ")
}

/// "5.1.1"
fn is_status(status: &str) -> bool {
    let numbers: Vec<&str> = status.split('.').collect();
    let is_number = |part: &&str| {
        (1..=3).contains(&part.len()) && part.bytes().all(|sign| sign.is_ascii_digit())
    };
    numbers.len() == 3 && numbers.iter().all(is_number)
}

fn is_address(text: &str) -> bool {
    let is_sign = |sign: char| sign.is_alphanumeric() || ".+-_=@".contains(sign);
    text.len() <= LONGEST_ADDRESS && text.matches('@').count() == 1 && text.chars().all(is_sign)
}
