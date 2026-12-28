use std::{fmt::Debug, sync::Arc};

use async_imap::Client;
use letter_accounts::{Endpoint, Security};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, crypto::aws_lc_rs, pki_types::ServerName},
};

use super::{
    patience::{Line, Patience, PatientStream},
    wire::farewell,
};
use crate::domain::error::MailError;

/// Any byte stream an IMAP session can run over: TLS or, on loopback, TCP.
pub trait MailStream: AsyncRead + AsyncWrite + Unpin + Send + Debug {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + Debug> MailStream for T {}

pub type BoxedStream = Box<dyn MailStream>;

/// Opens the connection and leaves the client ready for a login.
pub(super) async fn connect(
    endpoint: &Endpoint,
    patience: &Patience,
    line: &Line,
) -> Result<Client<BoxedStream>, MailError> {
    timeout(patience.connect, open(endpoint, patience, line))
        .await
        .map_err(|_| MailError::Timeout {
            host: endpoint.host.clone(),
        })?
}

async fn open(
    endpoint: &Endpoint,
    patience: &Patience,
    line: &Line,
) -> Result<Client<BoxedStream>, MailError> {
    let tcp = TcpStream::connect((endpoint.host.as_str(), endpoint.port))
        .await
        .map_err(|source| connection_error(endpoint, source))?;
    let tcp = PatientStream::new(tcp, line.clone(), patience.silence);
    match endpoint.security {
        Security::Tls => greeted(Box::new(secure(endpoint, tcp).await?)).await,
        Security::Plain => greeted(Box::new(tcp)).await,
        Security::StartTls => {
            let mut client = Client::new(tcp);
            read_greeting(&mut client).await?;
            client.run_command_and_check_ok("STARTTLS", None).await?;
            let stream = secure(endpoint, client.into_inner()).await?;
            Ok(Client::new(Box::new(stream)))
        }
    }
}

async fn greeted(stream: BoxedStream) -> Result<Client<BoxedStream>, MailError> {
    let mut client = Client::new(stream);
    read_greeting(&mut client).await?;
    Ok(client)
}

async fn read_greeting<T>(client: &mut Client<T>) -> Result<(), MailError>
where
    T: AsyncRead + AsyncWrite + Unpin + Send + Debug,
{
    let greeting = client
        .read_response()
        .await
        .map_err(async_imap::error::Error::from)?
        .ok_or(async_imap::error::Error::ConnectionLost)?;
    // A full server says goodbye instead of hello.
    farewell(greeting.parsed()).map_or(Ok(()), Err)
}

async fn secure(
    endpoint: &Endpoint,
    tcp: PatientStream<TcpStream>,
) -> Result<tokio_rustls::client::TlsStream<PatientStream<TcpStream>>, MailError> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|error| connection_error(endpoint, std::io::Error::other(error)))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(endpoint.host.clone())
        .map_err(|_| MailError::InvalidHost(endpoint.host.clone()))?;
    TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await
        .map_err(|source| connection_error(endpoint, source))
}

fn connection_error(endpoint: &Endpoint, source: std::io::Error) -> MailError {
    MailError::Connection {
        host: endpoint.host.clone(),
        source,
    }
}
