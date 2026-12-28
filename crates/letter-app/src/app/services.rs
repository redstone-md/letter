use std::sync::Arc;

use letter_accounts::{
    AccountRepository, Credentials, KeyringSecretStore, MemorySecretStore, MicrosoftSignIn,
    Provider, SecretStore, SplitSecretStore,
};
use letter_core::{AppPaths, TomlFile};
use letter_html::{PageEngine, PictureLoader, RemotePictures};
use letter_mail::MailStore;
use letter_modules::{AiModule, AiOptions, Module, ModuleHost};
use letter_settings::Settings;
use rust_i18n::t;
use tokio::runtime::Runtime;

use super::{
    demo,
    gateway::{LocalGateway, MailGateway, OnlineGateway},
    spam_filter::SpamFilter,
};
use crate::shared::assets::Assets;

/// Id of the built-in AI module in the settings.
pub const AI_MODULE: &str = "ai";

/// The id under which Letter is registered with Microsoft. It is not a secret:
/// every sign-in shows it in the address of the page.
const MICROSOFT_CLIENT_ID: Option<&str> = option_env!("LETTER_MICROSOFT_CLIENT_ID");

/// Whether users can sign in without a registration of their own.
pub fn has_microsoft_id() -> bool {
    MICROSOFT_CLIENT_ID.is_some_and(|id| !id.trim().is_empty())
}

/// The user's own registration, or else the one of this build.
pub fn microsoft_id(settings: &Settings) -> &str {
    let own = settings.sign_in.microsoft_client_id.trim();
    if own.is_empty() {
        MICROSOFT_CLIENT_ID.unwrap_or_default()
    } else {
        own
    }
}

/// Everything below the user interface.
pub struct Services {
    /// Network work runs here, never on the interface thread.
    pub runtime: Runtime,
    pub paths: AppPaths,
    pub settings_file: TomlFile<Settings>,
    pub accounts: AccountRepository,
    pub secrets: Arc<dyn SecretStore>,
    /// What accounts log in with.
    pub credentials: Arc<Credentials>,
    pub store: Arc<MailStore>,
    pub gateway: Arc<dyn MailGateway>,
    pub spam: Arc<SpamFilter>,
    pub modules: Arc<ModuleHost>,
    pub ai: Arc<AiModule>,
    /// Draws designed messages.
    pub pages: Arc<PageEngine>,
    /// Fetches the pictures of messages the user trusts.
    pub pictures: Arc<dyn PictureLoader>,
    /// Whether accounts synchronise with their servers.
    pub is_online: bool,
}

impl Services {
    pub fn online(paths: AppPaths, settings: &Settings) -> anyhow::Result<Self> {
        let secrets: Arc<dyn SecretStore> = Arc::new(SplitSecretStore::new(
            KeyringSecretStore,
            KeyringSecretStore::LONGEST,
        ));
        let credentials = Self::credentials(&secrets, settings)?;
        let store = Arc::new(MailStore::open(&paths.mail_database())?);
        let gateway = Arc::new(OnlineGateway::new(store.clone(), credentials.clone()));
        let spam = SpamFilter::load(TomlFile::new(paths.spam_model()))?;
        Self::assemble(
            paths,
            settings,
            (secrets, credentials),
            store,
            gateway,
            spam,
            true,
        )
    }

    /// Sample mail in a temporary home that is never written to.
    pub fn demo(settings: &Settings) -> anyhow::Result<Self> {
        let home = std::env::temp_dir().join(format!("letter-demo-{}", std::process::id()));
        let store = Arc::new(MailStore::in_memory()?);
        demo::fill(&store)?;
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::default());
        let credentials = Self::credentials(&secrets, settings)?;
        Self::assemble(
            AppPaths::rooted(&home),
            settings,
            (secrets, credentials),
            store.clone(),
            Arc::new(LocalGateway::new(store)),
            SpamFilter::in_memory(),
            false,
        )
    }

    fn credentials(
        secrets: &Arc<dyn SecretStore>,
        settings: &Settings,
    ) -> anyhow::Result<Arc<Credentials>> {
        let id = microsoft_id(settings);
        let microsoft = MicrosoftSignIn::new(Provider::default(), id)?;
        Ok(Arc::new(Credentials::new(secrets.clone(), microsoft)))
    }

    fn assemble(
        paths: AppPaths,
        settings: &Settings,
        (secrets, credentials): (Arc<dyn SecretStore>, Arc<Credentials>),
        store: Arc<MailStore>,
        gateway: Arc<dyn MailGateway>,
        spam: SpamFilter,
        is_online: bool,
    ) -> anyhow::Result<Self> {
        let ai = Arc::new(AiModule::new(
            AiOptions::from_settings(settings.modules.options.get(AI_MODULE)),
            secrets.clone(),
            [
                t!("ai.name").into_owned(),
                t!("ai.description").into_owned(),
                t!("ai.summarize").into_owned(),
                t!("ai.reply").into_owned(),
            ],
        ));
        let modules = ModuleHost::new(
            paths.modules_dir(),
            vec![ai.clone() as Arc<dyn Module>],
            settings.modules.enabled.clone(),
        );
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let pictures: Arc<dyn PictureLoader> = if is_online {
            Arc::new(RemotePictures::new(runtime.handle().clone())?)
        } else {
            Arc::new(demo::Pictures)
        };
        Ok(Self {
            runtime,
            settings_file: TomlFile::new(paths.settings_file()),
            accounts: AccountRepository::new(paths.accounts_file()),
            paths,
            secrets,
            credentials,
            store,
            gateway,
            spam: Arc::new(spam),
            modules: Arc::new(modules),
            ai,
            pages: PageEngine::new(Assets::fonts().map(|font| font.into_owned()).collect()),
            pictures,
            is_online,
        })
    }

    pub fn demo_accounts() -> Vec<letter_accounts::Account> {
        demo::accounts()
    }
}
