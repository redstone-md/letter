//! Checks DKIM signatures on this computer, for mailboxes whose server writes
//! no results.

mod keys;
mod resolver;
mod verdict;
mod voucher;

pub use self::{resolver::DnsServers, voucher::Voucher};

use letter_core::SignatureCheck;
use mail_auth::{
    AuthenticatedMessage, DkimOutput, DkimResult, DnsError, Error, MessageAuthenticator,
    Parameters, dkim::VerifySignature, dns::ToFqdn,
};

use self::{keys::Keys, resolver::KeyDirectory, verdict::judge, voucher::vouch};

/// Checks the signatures of complete messages. Making one asks nothing: the
/// DNS resolver learns of a sender only when a message is checked, so whoever
/// has not agreed to that must not call `check`.
pub struct SignatureVerifier {
    directory: KeyDirectory,
}

impl SignatureVerifier {
    pub fn new(servers: DnsServers) -> Self {
        Self {
            directory: KeyDirectory::new(servers),
        }
    }

    /// One result for each signature that can be read, top to bottom. `raw`
    /// must be the whole message as it came: one missing byte breaks a
    /// signature.
    ///
    /// Never fails: what cannot be found out is `Unknown`. At most 16
    /// signatures are looked at, and all keys together get a few seconds.
    pub async fn check(&self, raw: &[u8]) -> Vec<SignatureCheck> {
        let judged = self.judged(raw, |message, outputs, keys| {
            outputs
                .iter()
                .filter_map(|output| judge(output, message, keys))
                .collect()
        });
        judged.await.unwrap_or_default()
    }

    /// Whether the sender signed the headers for leaving the list, as RFC 8058
    /// wants it before a one-click request. `raw` is the whole message.
    ///
    /// It asks the DNS about the sender, so only an act of the user may call it.
    pub async fn vouch(&self, raw: &[u8]) -> Voucher {
        let vouched = self.judged(raw, |message, outputs, keys| {
            let vouchers = outputs.iter().map(|output| vouch(output, message, keys));
            vouchers.max().unwrap_or_default()
        });
        vouched.await.unwrap_or_default()
    }

    /// Verifies the signatures and gives the outcome to `judge`. `None` for a
    /// message without any.
    async fn judged<T>(
        &self,
        raw: &[u8],
        judge: impl FnOnce(&AuthenticatedMessage<'_>, &[DkimOutput<'_>], &Keys) -> T,
    ) -> Option<T> {
        let message = AuthenticatedMessage::parse(raw)?;
        if message.dkim_signatures().is_empty() {
            return None;
        }
        // The library reads the keys from here only, so it sends no queries of
        // its own, which a sender could multiply with special tags.
        let offline = KeyDirectory::without_servers().ok()?;
        let mut keys = Keys::default();
        let wanted: Vec<_> = verify(&offline, &message, &keys)
            .await
            .iter()
            .filter(|output| needs_key(output))
            .filter_map(|output| output.signature())
            .map(|signature| signature.domain_key().to_fqdn().into())
            .collect();
        if !wanted.is_empty() {
            keys = Keys::new(self.directory.fetch(wanted).await);
        }
        let outputs = verify(&offline, &message, &keys).await;
        Some(judge(&message, &outputs, &keys))
    }
}

async fn verify<'x>(
    offline: &MessageAuthenticator,
    message: &'x AuthenticatedMessage<'x>,
    keys: &'x Keys,
) -> Vec<DkimOutput<'x>> {
    offline
        .verify_dkim(Parameters::new(message).with_cache(keys))
        .await
}

/// The text of the message fits this signature, so its key is worth a query.
fn needs_key(output: &DkimOutput<'_>) -> bool {
    matches!(
        output.result(),
        DkimResult::TempError(Error::Dns(DnsError::Resolver(_)))
    ) && !output.is_atps()
}
