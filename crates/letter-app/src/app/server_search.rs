//! Goes on with a search on the server of an account.

use letter_accounts::Account;
use letter_mail::{MailError, Placer, SearchQuery, ServerAnswer, ServerSearch, ServerSearchError};

use super::{demo, services::Services};

/// Runs on the network runtime, for up to a minute. Only a press of the user
/// leads here.
pub async fn ask_server(
    services: &Services,
    account: &Account,
    query: &SearchQuery,
    limit: usize,
) -> Result<ServerAnswer, ServerSearchError> {
    let store = services.store.clone();
    if !services.is_online {
        return demo::ask_server(&store, account, query, limit);
    }
    let credential = services.credentials.of(account).await;
    let credential = credential.map_err(MailError::from)?;
    let placer = Placer::new(store.clone(), services.desk.intake());
    let search = ServerSearch::new(store, placer);
    search.ask(account, &credential, query, limit).await
}
