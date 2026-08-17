use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
const PREFS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    #[serde(default = "default_base_url")]
    pub llm_base_url: String,
    #[serde(default)]
    pub vision_model: Option<String>,
    #[serde(default)]
    pub chat_model: Option<String>,
    #[serde(default = "default_true")]
    pub notifications: bool,
    #[serde(default)]
    pub cloud_enabled: bool,
    #[serde(default)]
    pub cloud_base_url: String,
    #[serde(default)]
    pub cloud_api_key: String,
}

fn default_base_url() -> String {
    std::env::var("LUMUS_LLM_BASE_URL")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

fn default_true() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            llm_base_url: default_base_url(),
            vision_model: None,
            chat_model: None,
            notifications: true,
            cloud_enabled: false,
            cloud_base_url: String::new(),
            cloud_api_key: String::new(),
        }
    }
}

impl Prefs {
    pub fn local_base(&self) -> String {
        let url = self.llm_base_url.trim().trim_end_matches('/');
        if url.is_empty() {
            DEFAULT_BASE_URL.into()
        } else {
            url.to_string()
        }
    }

    pub fn chat_base(&self) -> String {
        if self.cloud_enabled {
            let url = self.cloud_base_url.trim().trim_end_matches('/');
            if !url.is_empty() {
                return url.to_string();
            }
        }
        self.local_base()
    }

    pub fn using_cloud(&self) -> bool {
        self.cloud_enabled && !self.cloud_base_url.trim().is_empty()
    }

    pub fn view(&self) -> PrefsView {
        PrefsView {
            llm_base_url: self.local_base(),
            vision_model: nonempty(self.vision_model.as_deref()),
            chat_model: nonempty(self.chat_model.as_deref()),
            notifications: self.notifications,
            cloud_enabled: self.cloud_enabled,
            cloud_base_url: self.cloud_base_url.clone(),
            cloud_api_key_set: !self.cloud_api_key.trim().is_empty(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefsView {
    pub llm_base_url: String,
    pub vision_model: Option<String>,
    pub chat_model: Option<String>,
    pub notifications: bool,
    pub cloud_enabled: bool,
    pub cloud_base_url: String,
    pub cloud_api_key_set: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefsPatch {
    pub llm_base_url: Option<String>,
    pub vision_model: Option<String>,
    pub chat_model: Option<String>,
    pub notifications: Option<bool>,
    pub cloud_enabled: Option<bool>,
    pub cloud_base_url: Option<String>,
    pub cloud_api_key: Option<String>,
}

#[derive(Clone)]
pub struct PrefsStore {
    path: Arc<Mutex<Option<PathBuf>>>,
    inner: Arc<Mutex<Prefs>>,
}

impl Default for PrefsStore {
    fn default() -> Self {
        Self {
            path: Arc::new(Mutex::new(None)),
            inner: Arc::new(Mutex::new(Prefs::default())),
        }
    }
}

impl PrefsStore {
    pub fn load(&self, path: PathBuf) {
        let loaded = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Prefs>(&raw).ok())
            .unwrap_or_default();
        if let Ok(mut guard) = self.inner.lock() {
            *guard = loaded;
        }
        if let Ok(mut guard) = self.path.lock() {
            *guard = Some(path);
        }
    }

    pub fn snapshot(&self) -> Prefs {
        self.inner
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn notifications_enabled(&self) -> bool {
        self.snapshot().notifications
    }

    pub fn apply(&self, patch: PrefsPatch) -> Result<Prefs, String> {
        let mut prefs = self.snapshot();
        if let Some(url) = patch.llm_base_url {
            prefs.llm_base_url = url.trim().trim_end_matches('/').to_string();
        }
        if let Some(model) = patch.vision_model {
            prefs.vision_model = nonempty(Some(model.as_str()));
        }
        if let Some(model) = patch.chat_model {
            prefs.chat_model = nonempty(Some(model.as_str()));
        }
        if let Some(value) = patch.notifications {
            prefs.notifications = value;
        }
        if let Some(value) = patch.cloud_enabled {
            prefs.cloud_enabled = value;
        }
        if let Some(url) = patch.cloud_base_url {
            prefs.cloud_base_url = url.trim().trim_end_matches('/').to_string();
        }
        if let Some(key) = patch.cloud_api_key {
            prefs.cloud_api_key = key.trim().to_string();
        }
        self.replace(prefs)
    }

    pub fn set_vision_model(&self, id: Option<String>) -> Result<Prefs, String> {
        let mut prefs = self.snapshot();
        prefs.vision_model = id.and_then(|value| nonempty(Some(value.as_str())));
        self.replace(prefs)
    }

    pub fn set_chat_model(&self, id: Option<String>) -> Result<Prefs, String> {
        let mut prefs = self.snapshot();
        prefs.chat_model = id.and_then(|value| nonempty(Some(value.as_str())));
        self.replace(prefs)
    }

    fn replace(&self, prefs: Prefs) -> Result<Prefs, String> {
        {
            let mut guard = self.inner.lock().map_err(|err| err.to_string())?;
            *guard = prefs.clone();
        }
        self.persist(&prefs)?;
        Ok(prefs)
    }

    fn persist(&self, prefs: &Prefs) -> Result<(), String> {
        let path = self
            .path
            .lock()
            .map_err(|err| err.to_string())?
            .clone()
            .ok_or_else(|| "arquivo de preferências ainda não foi aberto".to_string())?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|err| err.to_string())?;
        }
        let raw = serde_json::to_string_pretty(prefs).map_err(|err| err.to_string())?;
        fs::write(&path, raw).map_err(|err| err.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

pub fn prefs_path(dir: &Path) -> PathBuf {
    dir.join(PREFS_FILE)
}

fn nonempty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}
