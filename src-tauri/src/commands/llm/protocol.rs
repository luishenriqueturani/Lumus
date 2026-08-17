use serde::{Deserialize, Serialize};

use super::types::ChatImage;

#[derive(Debug, Deserialize)]
pub(super) struct ModelsResponse {
    #[serde(default)]
    pub data: Option<Vec<ModelCard>>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ModelCard {
    pub id: String,
}

#[derive(Debug, Serialize)]
pub(super) struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub stream: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct ChatMessage {
    pub role: String,
    pub content: MessageContent,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum MessageContent {
    Text(String),
    Parts(Vec<ContentPart>),
}

#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub(super) enum ContentPart {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "image_url")]
    Image { image_url: ImageUrl },
}

#[derive(Debug, Serialize)]
pub(super) struct ImageUrl {
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct ChatResponse {
    #[serde(default)]
    pub error: Option<super::error::ApiErrorBody>,
}

#[derive(Debug, Deserialize)]
pub(super) struct StreamChunk {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub choices: Vec<StreamChoice>,
    #[serde(default)]
    pub error: Option<super::error::ApiErrorBody>,
}

#[derive(Debug, Deserialize)]
pub(super) struct StreamChoice {
    #[serde(default)]
    pub delta: Option<StreamDelta>,
}

#[derive(Debug, Deserialize)]
pub(super) struct StreamDelta {
    #[serde(default)]
    pub content: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ShowResponse {
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub modelfile: Option<String>,
    #[serde(default)]
    pub details: Option<ShowDetails>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ShowDetails {
    #[serde(default)]
    pub family: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct PullLine {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub completed: Option<u64>,
    #[serde(default)]
    pub total: Option<u64>,
}

impl ShowResponse {
    pub(super) fn is_vision(&self) -> bool {
        self.capabilities
            .iter()
            .any(|capability| capability.eq_ignore_ascii_case("vision"))
            || self
                .modelfile
                .as_deref()
                .is_some_and(|file| file.to_ascii_lowercase().contains("projector"))
    }

    pub(super) fn family(&self) -> Option<String> {
        self.details
            .as_ref()
            .map(|details| details.family.clone())
            .filter(|family| !family.is_empty())
    }
}

impl ChatImage {
    pub(super) fn into_content(self, prompt: String) -> MessageContent {
        let mime = if self.mime.is_empty() {
            "image/png"
        } else {
            &self.mime
        };
        MessageContent::Parts(vec![
            ContentPart::Text { text: prompt },
            ContentPart::Image {
                image_url: ImageUrl {
                    url: format!("data:{mime};base64,{}", self.base64),
                },
            },
        ])
    }
}

pub(super) fn user_message(model: String, content: MessageContent) -> ChatRequest {
    ChatRequest {
        model,
        messages: vec![ChatMessage {
            role: "user".into(),
            content,
        }],
        stream: true,
    }
}

pub(super) fn first_available<'a>(
    available: &[String],
    names: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    names
        .into_iter()
        .find(|name| available.iter().any(|id| id == name))
        .map(str::to_string)
}

pub(super) fn env_model(keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        std::env::var(key)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    })
}

pub(super) fn require_name(name: String, empty: &str) -> Result<String, super::error::LlmError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        Err(super::error::LlmError::other(empty))
    } else {
        Ok(name)
    }
}
