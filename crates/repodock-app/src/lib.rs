pub mod account_service;
pub mod batch_scheduler;
pub mod collection_service;
pub mod remote_service;
pub mod settings_service;
pub mod unified_service;
pub mod update_service;
pub mod watch_service;

use std::sync::Arc;

use repodock_core::traits::{BatchEventSink, GitEngine, InMemorySecretVault, NoopBatchEventSink, SecretVault};
use repodock_db::Database;
use repodock_git::HybridGitEngine;
use repodock_github::{GitHubClient, HttpTransport, OsKeyringVault, ReqwestHttpTransport};

pub use account_service::AccountService;
pub use batch_scheduler::BatchTaskScheduler;
pub use collection_service::CollectionService;
pub use remote_service::RemoteRepoService;
pub use settings_service::SettingsService;
pub use unified_service::UnifiedRepoService;
pub use update_service::UpdateService;
pub use watch_service::RepoWatchService;

#[derive(Clone)]
pub struct AppServices {
    pub db: Database,
    pub git: Arc<dyn GitEngine>,
    pub vault: Arc<dyn SecretVault>,
    pub events: Arc<dyn BatchEventSink>,
    pub accounts: AccountService,
    pub remotes: RemoteRepoService,
    pub repos: UnifiedRepoService,
    pub collections: CollectionService,
    pub batch: BatchTaskScheduler,
    pub watch: RepoWatchService,
    pub settings: SettingsService,
    pub updates: UpdateService,
}

impl AppServices {
    pub fn new(db: Database, events: Option<Arc<dyn BatchEventSink>>) -> Self {
        let vault: Arc<dyn SecretVault> = Arc::new(OsKeyringVault::new());
        let transport: Arc<dyn HttpTransport> = Arc::new(ReqwestHttpTransport::default());
        Self::build(db, Arc::new(HybridGitEngine::new()), vault, transport, events)
    }

    pub fn new_for_test(
        db: Database,
        transport: Arc<dyn HttpTransport>,
        events: Option<Arc<dyn BatchEventSink>>,
    ) -> Self {
        let vault: Arc<dyn SecretVault> = Arc::new(InMemorySecretVault::new());
        Self::build(db, Arc::new(HybridGitEngine::new()), vault, transport, events)
    }

    pub fn with_custom_git(
        db: Database,
        git: Arc<dyn GitEngine>,
        events: Option<Arc<dyn BatchEventSink>>,
    ) -> Self {
        let vault: Arc<dyn SecretVault> = Arc::new(InMemorySecretVault::new());
        let transport: Arc<dyn HttpTransport> = Arc::new(repodock_github::MockHttpTransport::new());
        Self::build(db, git, vault, transport, events)
    }

    fn build(
        db: Database,
        git: Arc<dyn GitEngine>,
        vault: Arc<dyn SecretVault>,
        transport: Arc<dyn HttpTransport>,
        events: Option<Arc<dyn BatchEventSink>>,
    ) -> Self {
        let sink: Arc<dyn BatchEventSink> = events.unwrap_or_else(|| Arc::new(NoopBatchEventSink));
        let github = Arc::new(GitHubClient::new(transport.clone()));
        let accounts = AccountService::new(db.clone(), vault.clone(), transport.clone(), sink.clone());
        let remotes = RemoteRepoService::new(db.clone(), accounts.clone(), github, sink.clone());
        let repos = UnifiedRepoService::new(
            db.clone(),
            git.clone(),
            accounts.clone(),
            remotes.clone(),
            sink.clone(),
        );
        let collections = CollectionService::new(db.clone(), sink.clone());
        let batch = BatchTaskScheduler::new(
            db.clone(),
            repos.clone(),
            remotes.clone(),
            accounts.clone(),
            git.clone(),
            sink.clone(),
        );
        let watch = RepoWatchService::new(db.clone(), git.clone(), sink.clone());
        let settings = SettingsService::new(db.clone(), git.clone(), sink.clone());
        let updates = UpdateService::new(db.clone(), transport, accounts.clone());

        Self {
            db,
            git,
            vault,
            events: sink,
            accounts,
            remotes,
            repos,
            collections,
            batch,
            watch,
            settings,
            updates,
        }
    }

    pub fn ensure_seed_defaults(&self) -> repodock_core::error::AppResult<()> {
        self.collections.ensure_default_collections()
    }
}
