//! Whose word is taken for the certificate of a server: the public authorities
//! that Letter brings along, and those that this computer trusts. A virus
//! scanner that reads mail, or a company, adds its own there.

use std::sync::{Arc, OnceLock};

use letter_accounts::Endpoint;
use lettre::transport::smtp::client::{Certificate, CertificateStore, TlsParameters};
use tokio_rustls::rustls::{
    self, ClientConfig, RootCertStore, crypto::aws_lc_rs, pki_types::CertificateDer,
};

/// Reads them once; a change counts after the next start.
fn of_this_computer() -> &'static [CertificateDer<'static>] {
    static FOUND: OnceLock<Vec<CertificateDer<'static>>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let found = rustls_native_certs::load_native_certs();
        for error in &found.errors {
            tracing::debug!(%error, "a certificate of the system cannot be read");
        }
        // Old ones that nobody can use would spoil the whole list.
        let mut scratch = RootCertStore::empty();
        let usable = found.certs.into_iter();
        usable
            .filter(|it| scratch.add(it.clone()).is_ok())
            .collect()
    })
}

/// How to speak to mail servers over TLS.
pub(super) fn config() -> Result<Arc<ClientConfig>, rustls::Error> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if let Some(config) = CONFIG.get() {
        return Ok(config.clone());
    }
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    roots.add_parsable_certificates(of_this_computer().iter().cloned());
    let config = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(CONFIG.get_or_init(|| Arc::new(config)).clone())
}

/// The same for the library that sends mail.
pub(super) fn for_smtp(server: &Endpoint) -> Result<TlsParameters, lettre::transport::smtp::Error> {
    let builder = TlsParameters::builder(server.host.clone())
        .certificate_store(CertificateStore::WebpkiRoots);
    let mut own = of_this_computer().iter();
    own.try_fold(builder, |builder, der| {
        Ok(builder.add_root_certificate(Certificate::from_der(der.to_vec())?))
    })?
    .build()
}
