use std::sync::Arc;

use letter_accounts::{
    AccountRepository, BrowserSignIn, Credentials, KeyringSecretStore, MemorySecretStore,
    OAuthProvider, SecretStore, SplitSecretStore,
};
use letter_core::{AppPaths, TomlFile};
use letter_html::{PageEngine, PictureLoader, RemotePictures};
use letter_mail::{DnsServers, LocalSignatureCheck, MailStore, SignatureVerifier};
use letter_modules::{AiModule, AiOptions, Module, ModuleHost, ModuleManifest};
use letter_settings::{ReplyBook, Settings};
use letter_work::WorkStore;
use rust_i18n::t;
use tokio::runtime::Runtime;

use super::{
    backup::Backup,
    demo,
    dispatch::Dispatch,
    gateway::{LocalGateway, MailGateway, OnlineGateway},
    presence::instance::Owner,
    registrations::registration,
    spam_filter::SpamFilter,
    triage::Desk,
    updates::Updater,
};
use crate::{shared::assets::Assets, translation::Translation};

/// Id of the built-in AI module in the settings.
pub const AI_MODULE: &str = "ai";

/// Threads that wait for the disk and for names of servers. There is one
/// database to write to, and every thread keeps memory of its own.
pub const BLOCKING_THREADS: usize = 8;

/// Everything below the user interface.
pub struct Services {
    /// Network work runs here, never on the interface thread.
    pub runtime: Runtime,
    pub paths: AppPaths,
    pub settings_file: TomlFile<Settings>,
    pub accounts: Arc<AccountRepository>,
    pub secrets: Arc<dyn SecretStore>,
    /// What accounts log in with.
    pub credentials: Arc<Credentials>,
    pub store: Arc<MailStore>,
    /// Cases, decisions and everything else that must not be lost.
    pub work: Arc<WorkStore>,
    /// Decides where mail stands.
    pub desk: Arc<Desk>,
    /// Changes, drafts and letters on their way to servers.
    pub dispatch: Arc<Dispatch>,
    /// Copies of everything that no server has.
    pub backup: Arc<Backup>,
    /// `None` in the demo, which asks nobody.
    pub updates: Option<Updater>,
    /// Texts the user writes again and again.
    pub replies: Arc<ReplyBook>,
    pub gateway: Arc<dyn MailGateway>,
    pub spam: Arc<SpamFilter>,
    pub modules: Arc<ModuleHost>,
    pub ai: Arc<AiModule>,
    /// Draws designed messages.
    pub pages: Arc<PageEngine>,
    /// Fetches the pictures of messages the user trusts.
    pub pictures: Arc<dyn PictureLoader>,
    /// Shows mail in another language. `None` when its languages have no place.
    pub translation: Option<Arc<Translation>>,
    /// Whether accounts synchronise with their servers.
    pub is_online: bool,
}

impl Services {
    /// The modules, those of Letter in the language that is spoken now.
    pub fn manifests(&self) -> Vec<ModuleManifest> {
        let mut manifests = self.modules.manifests();
        if let Some(ai) = manifests.iter_mut().find(|it| it.id == AI_MODULE) {
            let [name, description, summarize, reply] = ai_words();
            (ai.name, ai.description) = (name, description);
            for (action, title) in ai.actions.iter_mut().zip([summarize, reply]) {
                action.title = title;
            }
        }
        manifests
    }

    /// Only the program that owns the data folder may have them: a second one
    /// would send the letters of the first.
    pub fn online(paths: AppPaths, settings: &Settings, _: &Owner) -> anyhow::Result<Self> {
        let secrets: Arc<dyn SecretStore> = Arc::new(SplitSecretStore::new(
            KeyringSecretStore,
            KeyringSecretStore::LONGEST,
        ));
        let credentials = Self::credentials(&secrets, settings)?;
        let store = Arc::new(MailStore::open(&paths.mail_database())?);
        let gateway = Arc::new(OnlineGateway::new(store.clone(), credentials.clone()));
        let work = WorkStore::open(&paths.work_database(), &paths.work_copies_dir())?;
        let spam = TomlFile::new(paths.spam_model());
        let spam = SpamFilter::load(spam, settings.spam.threshold)?;
        let services = Self::assemble(
            paths,
            settings,
            (secrets, credentials),
            (store, Arc::new(work)),
            gateway,
            spam,
            true,
        )?;
        if let Err(error) = services.adopt_early_drafts() {
            tracing::error!(%error, "drafts of the first composer wait");
        }
        Ok(services)
    }

    fn adopt_early_drafts(&self) -> anyhow::Result<()> {
        Ok(self.dispatch.adopt_early_drafts(&self.accounts.list()?)?)
    }

    /// Sample mail in a temporary home that is never written to.
    pub fn demo(settings: &Settings) -> anyhow::Result<Self> {
        let home = std::env::temp_dir().join(format!("letter-demo-{}", std::process::id()));
        let store = Arc::new(MailStore::in_memory()?);
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::default());
        let credentials = Self::credentials(&secrets, settings)?;
        let services = Self::assemble(
            AppPaths::rooted(&home),
            settings,
            (secrets, credentials),
            (store.clone(), Arc::new(WorkStore::in_memory()?)),
            Arc::new(LocalGateway::new(store)),
            SpamFilter::in_memory(settings.spam.threshold),
            false,
        )?;
        demo::fill(&services)?;
        Ok(services)
    }

    /// Like the real program, but nothing outlives it outside of `home`.
    #[cfg(test)]
    pub fn in_home(home: &std::path::Path) -> anyhow::Result<Self> {
        let settings = Settings::default();
        let store = Arc::new(MailStore::in_memory()?);
        let secrets: Arc<dyn SecretStore> = Arc::new(MemorySecretStore::default());
        let credentials = Self::credentials(&secrets, &settings)?;
        Self::assemble(
            AppPaths::rooted(home),
            &settings,
            (secrets, credentials.clone()),
            (store.clone(), Arc::new(WorkStore::in_memory()?)),
            Arc::new(OnlineGateway::new(store, credentials)),
            SpamFilter::in_memory(settings.spam.threshold),
            true,
        )
    }

    pub(super) fn credentials(
        secrets: &Arc<dyn SecretStore>,
        settings: &Settings,
    ) -> anyhow::Result<Arc<Credentials>> {
        let sign_ins = [OAuthProvider::microsoft(), OAuthProvider::google()]
            .into_iter()
            .map(|provider| {
                let registration = registration(provider.service, settings);
                BrowserSignIn::new(provider, registration)
            })
            .collect::<Result<_, _>>()?;
        Ok(Arc::new(Credentials::new(secrets.clone(), sign_ins)))
    }

    fn assemble(
        paths: AppPaths,
        settings: &Settings,
        (secrets, credentials): (Arc<dyn SecretStore>, Arc<Credentials>),
        (store, work): (Arc<MailStore>, Arc<WorkStore>),
        gateway: Arc<dyn MailGateway>,
        spam: SpamFilter,
        is_online: bool,
    ) -> anyhow::Result<Self> {
        let ai = Arc::new(AiModule::new(
            AiOptions::from_settings(settings.modules.options.get(AI_MODULE)),
            secrets.clone(),
            ai_words(),
        ));
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(BLOCKING_THREADS)
            .enable_all()
            .build()?;
        let signatures = LocalSignatureCheck::new(
            store.clone(),
            SignatureVerifier::new(DnsServers::System),
            runtime.handle().clone(),
        );
        let spam = Arc::new(spam);
        let desk = Desk::new(store.clone(), work.clone(), spam.clone(), signatures);
        let dispatch = Dispatch::new(store.clone(), work.clone())?;
        if let Err(error) = dispatch.resume() {
            // A file of a newer Letter can only be read, and the user is told.
            tracing::error!(%error, "changes and letters of the last run wait");
        }
        let modules = ModuleHost::new(
            paths.modules_dir(),
            vec![ai.clone() as Arc<dyn Module>],
            settings.modules.enabled.clone(),
        );
        let pictures: Arc<dyn PictureLoader> = if is_online {
            Arc::new(RemotePictures::new(runtime.handle().clone())?)
        } else {
            Arc::new(demo::Pictures)
        };
        let replies = Arc::new(ReplyBook::new(paths.replies_file()));
        let accounts = Arc::new(AccountRepository::new(paths.accounts_file()));
        let backup = Backup::new(
            work.clone(),
            accounts.clone(),
            replies.clone(),
            paths.clone(),
        );
        // Tests ask nobody.
        let has_updates = is_online && !cfg!(test);
        let updates = has_updates.then(|| Updater::new(&paths)).flatten();
        let translation = if is_online {
            let here = Translation::on_this_computer(&paths);
            here.inspect_err(|error| tracing::error!(%error, "mail cannot be translated"))
                .ok()
        } else {
            Some(demo::translation())
        };
        Ok(Self {
            translation: translation.map(Arc::new),
            runtime,
            settings_file: TomlFile::new(paths.settings_file()),
            accounts,
            backup: Arc::new(backup),
            updates,
            paths,
            secrets,
            credentials,
            store,
            work,
            desk: Arc::new(desk),
            dispatch: Arc::new(dispatch),
            replies,
            gateway,
            spam,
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

/// The name of the built-in module, what it does, and its two actions.
fn ai_words() -> [String; 4] {
    ["ai.name", "ai.description", "ai.summarize", "ai.reply"].map(|key| t!(key).into_owned())
}
