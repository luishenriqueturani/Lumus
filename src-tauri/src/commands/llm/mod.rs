mod chat;
mod error;
mod http;
mod models;
mod protocol;
mod types;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use reqwest::Client;

use crate::catalog::ModelCatalog;
use crate::prefs::PrefsStore;

pub use error::LlmError;
pub use types::{ChatImage, ChatReply, LlmStatus, ModelEntry, PullProgress};

#[derive(Clone)]
pub struct LlmClient {
    http: Client,
    prefs: PrefsStore,
    catalog: Arc<ModelCatalog>,
    cancel: Arc<AtomicBool>,
    pull_cancel: Arc<AtomicBool>,
}

impl LlmClient {
    pub fn new(prefs: PrefsStore) -> Self {
        let http = Client::builder()
            .connect_timeout(http::PING_TIMEOUT)
            .build()
            .expect("cliente HTTP");

        Self {
            http,
            prefs,
            catalog: Arc::new(ModelCatalog::default()),
            cancel: Arc::new(AtomicBool::new(false)),
            pull_cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn prefs(&self) -> &PrefsStore {
        &self.prefs
    }

    pub fn attach_catalog(&self, path: std::path::PathBuf) -> Result<(), String> {
        self.catalog.open(path)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn cancel_pull(&self) {
        self.pull_cancel.store(true, Ordering::SeqCst);
    }

    fn throw_if(&self, flag: &AtomicBool) -> Result<(), LlmError> {
        if flag.load(Ordering::SeqCst) {
            Err(LlmError::cancelled())
        } else {
            Ok(())
        }
    }

    fn throw_if_cancelled(&self) -> Result<(), LlmError> {
        self.throw_if(&self.cancel)
    }

    fn throw_if_pull_cancelled(&self) -> Result<(), LlmError> {
        self.throw_if(&self.pull_cancel)
    }
}
