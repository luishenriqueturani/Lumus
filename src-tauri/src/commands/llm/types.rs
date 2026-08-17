use serde::{Deserialize, Serialize};

use crate::catalog::CatalogEntry;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmStatus {
    pub online: bool,
    pub base_url: String,
    pub models: Vec<String>,
    pub vision_model: Option<String>,
    pub vision_ready: bool,
    pub vision_models: Vec<String>,
    pub preferred_vision: String,
    pub using_cloud: bool,
    pub notifications: bool,
    pub chat_model: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatReply {
    pub model: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatImage {
    pub mime: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullProgress {
    pub status: String,
    pub completed: Option<u64>,
    pub total: Option<u64>,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEntry {
    pub id: String,
    pub family: Option<String>,
    pub vision: bool,
    pub installed: bool,
    pub preferred: bool,
    pub active_vision: bool,
    pub active_chat: bool,
}

impl ModelEntry {
    pub(super) fn from_catalog(
        entry: CatalogEntry,
        active_vision: &Option<String>,
        active_chat: &Option<String>,
    ) -> Self {
        Self {
            active_vision: active_vision.as_deref() == Some(entry.id.as_str()),
            active_chat: active_chat.as_deref() == Some(entry.id.as_str()),
            id: entry.id,
            family: entry.family,
            vision: entry.vision,
            installed: entry.installed,
            preferred: entry.preferred,
        }
    }

    pub(super) fn suggested(id: &str) -> Self {
        Self {
            id: id.into(),
            family: None,
            vision: true,
            installed: false,
            preferred: true,
            active_vision: false,
            active_chat: false,
        }
    }
}
