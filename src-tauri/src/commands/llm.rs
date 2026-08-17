use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
const PING_TIMEOUT: Duration = Duration::from_secs(2);
const CHAT_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone)]
pub struct LlmClient {
    http: Client,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmStatus {
    pub online: bool,
    pub base_url: String,
    pub models: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatReply {
    pub model: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmError {
    pub kind: String,
    pub message: String,
    pub hint: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    #[serde(default)]
    data: Option<Vec<ModelCard>>,
}

#[derive(Debug, Deserialize)]
struct ModelCard {
    id: String,
}

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<ChatChoice>,
    #[serde(default)]
    error: Option<ApiErrorBody>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Debug, Deserialize)]
struct ChatChoiceMessage {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ApiErrorBody {
    Object { message: Option<String> },
    Text(String),
}

impl LlmError {
    fn offline(base_url: &str) -> Self {
        Self {
            kind: "offline".into(),
            message: "O runtime local não está respondendo.".into(),
            hint: Some(format!(
                "Inicie o Ollama (`sudo systemctl start ollama`) e confira {base_url}."
            )),
        }
    }

    fn timeout(action: &str) -> Self {
        Self {
            kind: "timeout".into(),
            message: format!("O runtime local demorou demais para {action}."),
            hint: Some("Se o modelo ainda está carregando na GPU, tente de novo em alguns segundos.".into()),
        }
    }

    fn no_models() -> Self {
        Self {
            kind: "empty".into(),
            message: "Nenhum modelo instalado no runtime local.".into(),
            hint: Some("Baixe um modelo, por exemplo: ollama pull qwen2.5vl:7b".into()),
        }
    }

    fn http(status: u16, body: &str) -> Self {
        let hint = if status == 404 {
            Some("Confira se o modelo existe: ollama list".into())
        } else {
            None
        };
        Self {
            kind: "http".into(),
            message: format!("O runtime respondeu {status}: {}", trim_body(body)),
            hint,
        }
    }

    fn other(message: impl Into<String>) -> Self {
        Self {
            kind: "other".into(),
            message: message.into(),
            hint: None,
        }
    }
}

impl LlmClient {
    pub fn from_env() -> Self {
        let base_url = std::env::var("LUMUS_LLM_BASE_URL")
            .ok()
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

        let http = Client::builder()
            .connect_timeout(PING_TIMEOUT)
            .timeout(CHAT_TIMEOUT)
            .build()
            .expect("cliente HTTP");

        Self { http, base_url }
    }

    pub async fn status(&self) -> Result<LlmStatus, LlmError> {
        let models = self.list_models().await?;
        Ok(LlmStatus {
            online: true,
            base_url: self.base_url.clone(),
            models,
        })
    }

    pub async fn chat(&self, prompt: String, model: Option<String>) -> Result<ChatReply, LlmError> {
        let prompt = prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(LlmError::other("Escreva uma pergunta antes de enviar."));
        }

        let models = self.list_models().await?;
        let model = pick_model(&models, model)?;

        let request = ChatRequest {
            model: model.clone(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: prompt,
            }],
            stream: false,
        };

        let response = self
            .http
            .post(self.url("/v1/chat/completions"))
            .timeout(CHAT_TIMEOUT)
            .json(&request)
            .send()
            .await
            .map_err(|err| map_reqwest(err, "gerar texto", &self.base_url))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| LlmError::other(err.to_string()))?;

        if !status.is_success() {
            return Err(parse_api_error(status.as_u16(), &body));
        }

        let parsed: ChatResponse =
            serde_json::from_str(&body).map_err(|err| LlmError::other(err.to_string()))?;
        if let Some(error) = parsed.error {
            return Err(LlmError::http(status.as_u16(), &error.as_text()));
        }

        let text = parsed
            .choices
            .first()
            .and_then(|choice| choice.message.content.as_ref())
            .map(|content| content.trim().to_string())
            .filter(|content| !content.is_empty())
            .ok_or_else(|| LlmError::other("O modelo devolveu uma resposta vazia."))?;

        Ok(ChatReply {
            model: parsed.model.unwrap_or(model),
            text,
        })
    }

    async fn list_models(&self) -> Result<Vec<String>, LlmError> {
        let response = self
            .http
            .get(self.url("/v1/models"))
            .timeout(PING_TIMEOUT)
            .send()
            .await
            .map_err(|err| map_reqwest(err, "verificar o status", &self.base_url))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| LlmError::other(err.to_string()))?;

        if !status.is_success() {
            return Err(parse_api_error(status.as_u16(), &body));
        }

        let parsed: ModelsResponse =
            serde_json::from_str(&body).map_err(|err| LlmError::other(err.to_string()))?;
        Ok(parsed
            .data
            .unwrap_or_default()
            .into_iter()
            .map(|model| model.id)
            .filter(|id| !id.is_empty())
            .collect())
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }
}

fn pick_model(available: &[String], requested: Option<String>) -> Result<String, LlmError> {
    if let Some(name) = requested.filter(|value| !value.trim().is_empty()) {
        return Ok(name);
    }
    if let Ok(from_env) = std::env::var("LUMUS_LLM_MODEL") {
        let name = from_env.trim().to_string();
        if !name.is_empty() {
            return Ok(name);
        }
    }
    available
        .first()
        .cloned()
        .ok_or_else(LlmError::no_models)
}

fn map_reqwest(err: reqwest::Error, action: &str, base_url: &str) -> LlmError {
    if err.is_timeout() {
        LlmError::timeout(action)
    } else if err.is_connect() {
        LlmError::offline(base_url)
    } else {
        LlmError::other(err.without_url().to_string())
    }
}

fn parse_api_error(status: u16, body: &str) -> LlmError {
    if let Ok(parsed) = serde_json::from_str::<ChatResponse>(body) {
        if let Some(error) = parsed.error {
            return LlmError::http(status, &error.as_text());
        }
    }
    LlmError::http(status, body)
}

fn trim_body(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.len() > 280 {
        format!("{}…", &trimmed[..280])
    } else if trimmed.is_empty() {
        "sem detalhes".into()
    } else {
        trimmed.to_string()
    }
}

impl ApiErrorBody {
    fn as_text(&self) -> String {
        match self {
            Self::Object { message } => message.clone().unwrap_or_else(|| "erro do runtime".into()),
            Self::Text(text) => text.clone(),
        }
    }
}
