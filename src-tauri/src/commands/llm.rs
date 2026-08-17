use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::catalog::{ModelCatalog, PREFERRED_VISION};

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
const PING_TIMEOUT: Duration = Duration::from_secs(2);
const CHAT_TIMEOUT: Duration = Duration::from_secs(90);
const DEFAULT_VISION_PROMPT: &str = "Analise esta captura no contexto de estudo: explique o conteúdo, destaque o essencial e sugira o próximo passo.";
const REMOTE_CATALOG_STALE_SECS: i64 = 24 * 60 * 60;

#[derive(Clone)]
pub struct LlmClient {
    http: Client,
    pub base_url: String,
    catalog: Arc<ModelCatalog>,
    cancel: Arc<AtomicBool>,
}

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
#[serde(rename_all = "camelCase")]
pub struct ChatImage {
    pub mime: String,
    pub base64: String,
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
    content: MessageContent,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum MessageContent {
    Text(String),
    Parts(Vec<ContentPart>),
}

#[derive(Debug, Serialize)]
#[serde(tag = "type")]
enum ContentPart {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "image_url")]
    Image { image_url: ImageUrl },
}

#[derive(Debug, Serialize)]
struct ImageUrl {
    url: String,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    error: Option<ApiErrorBody>,
}

#[derive(Debug, Deserialize)]
struct StreamChunk {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<StreamChoice>,
    #[serde(default)]
    error: Option<ApiErrorBody>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    #[serde(default)]
    delta: Option<StreamDelta>,
}

#[derive(Debug, Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ShowResponse {
    #[serde(default)]
    capabilities: Vec<String>,
    #[serde(default)]
    modelfile: Option<String>,
    #[serde(default)]
    details: Option<ShowDetails>,
}

#[derive(Debug, Deserialize)]
struct ShowDetails {
    #[serde(default)]
    family: String,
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
            hint: Some(format!("Baixe um modelo, por exemplo: ollama pull {PREFERRED_VISION}")),
        }
    }

    fn no_vision() -> Self {
        Self {
            kind: "empty".into(),
            message: "Nenhum modelo de visão instalado.".into(),
            hint: Some(format!(
                "Para analisar a tela: ollama pull {PREFERRED_VISION}"
            )),
        }
    }

    fn http(status: u16, body: &str) -> Self {
        let hint = if status == 404 {
            Some(format!("Confira se o modelo existe: ollama list — sugestão {PREFERRED_VISION}"))
        } else {
            None
        };
        Self {
            kind: "http".into(),
            message: format!("O runtime respondeu {status}: {}", trim_body(body)),
            hint,
        }
    }

    fn cancelled() -> Self {
        Self {
            kind: "cancelled".into(),
            message: "Análise cancelada.".into(),
            hint: None,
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

        Self {
            http,
            base_url,
            catalog: Arc::new(ModelCatalog::default()),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn attach_catalog(&self, path: std::path::PathBuf) -> Result<(), String> {
        self.catalog.open(path)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn throw_if_cancelled(&self) -> Result<(), LlmError> {
        if self.cancel.load(Ordering::SeqCst) {
            Err(LlmError::cancelled())
        } else {
            Ok(())
        }
    }

    pub async fn status(&self) -> Result<LlmStatus, LlmError> {
        let models = self.list_models().await?;
        self.refresh_catalog(&models).await;
        let vision_model = self.pick_vision_model(&models, None).ok();
        let vision_models = self.catalog.installed_vision();
        Ok(LlmStatus {
            online: true,
            base_url: self.base_url.clone(),
            vision_ready: vision_model.is_some(),
            vision_model,
            vision_models,
            preferred_vision: self.catalog.preferred_vision(),
            models,
        })
    }

    pub async fn chat(
        &self,
        prompt: String,
        model: Option<String>,
        image: Option<ChatImage>,
        on_chunk: Channel<String>,
    ) -> Result<ChatReply, LlmError> {
        self.cancel.store(false, Ordering::SeqCst);
        let mut prompt = prompt.trim().to_string();
        let has_image = image.as_ref().is_some_and(|img| !img.base64.is_empty());
        if prompt.is_empty() {
            if has_image {
                prompt = DEFAULT_VISION_PROMPT.into();
            } else {
                return Err(LlmError::other("Escreva uma pergunta antes de enviar."));
            }
        }

        let models = self.list_models().await?;
        self.throw_if_cancelled()?;
        self.refresh_catalog(&models).await;
        self.throw_if_cancelled()?;
        let model = if has_image {
            self.pick_vision_model(&models, model)?
        } else {
            pick_model(&models, model)?
        };

        let content = if let Some(image) = image.filter(|img| !img.base64.is_empty()) {
            let mime = if image.mime.is_empty() {
                "image/png".into()
            } else {
                image.mime
            };
            MessageContent::Parts(vec![
                ContentPart::Text { text: prompt },
                ContentPart::Image {
                    image_url: ImageUrl {
                        url: format!("data:{mime};base64,{}", image.base64),
                    },
                },
            ])
        } else {
            MessageContent::Text(prompt)
        };

        let request = ChatRequest {
            model: model.clone(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content,
            }],
            stream: true,
        };

        let response = self
            .http
            .post(self.url("/v1/chat/completions"))
            .timeout(CHAT_TIMEOUT)
            .json(&request)
            .send()
            .await
            .map_err(|err| map_reqwest(err, "gerar texto", &self.base_url))?;
        self.throw_if_cancelled()?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .map_err(|err| LlmError::other(err.to_string()))?;
            return Err(parse_api_error(status.as_u16(), &body));
        }

        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        let mut full = String::new();
        let mut model_name = model;

        while let Some(item) = stream.next().await {
            self.throw_if_cancelled()?;
            let bytes = item.map_err(|err| map_reqwest(err, "gerar texto", &self.base_url))?;
            buffer.push_str(&String::from_utf8_lossy(&bytes));

            while let Some(idx) = buffer.find('\n') {
                self.throw_if_cancelled()?;
                let line = buffer[..idx].trim().to_string();
                buffer.drain(..=idx);
                consume_sse_line(&line, &mut full, &mut model_name, &on_chunk)?;
            }
        }

        if !buffer.trim().is_empty() {
            consume_sse_line(buffer.trim(), &mut full, &mut model_name, &on_chunk)?;
        }

        let text = full.trim().to_string();
        if text.is_empty() {
            return Err(LlmError::other("O modelo devolveu uma resposta vazia."));
        }

        Ok(ChatReply {
            model: model_name,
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

    async fn refresh_catalog(&self, installed: &[String]) {
        self.refresh_remote_catalog().await;
        for id in installed {
            if !self.catalog.needs_refresh(id) {
                continue;
            }
            match self.show_model(id).await {
                Ok((family, capabilities, vision)) => {
                    if let Err(err) =
                        self.catalog
                            .upsert_runtime(id, family.as_deref(), vision, &capabilities)
                    {
                        eprintln!("Lumus: catálogo {id}: {err}");
                    }
                }
                Err(err) => {
                    eprintln!("Lumus: não inspecionou {id}: {}", err.message);
                }
            }
        }
        if let Err(err) = self.catalog.mark_installed(installed) {
            eprintln!("Lumus: catálogo installed: {err}");
        }
    }

    async fn refresh_remote_catalog(&self) {
        let Ok(url) = std::env::var("LUMUS_MODEL_CATALOG_URL") else {
            return;
        };
        let url = url.trim().to_string();
        if url.is_empty() {
            return;
        }
        if let Some(last) = self.catalog.last_remote_sync() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            if now - last < REMOTE_CATALOG_STALE_SECS {
                return;
            }
        }
        let response = match self
            .http
            .get(&url)
            .timeout(PING_TIMEOUT)
            .send()
            .await
        {
            Ok(response) => response,
            Err(err) => {
                eprintln!("Lumus: catálogo remoto: {err}");
                return;
            }
        };
        if !response.status().is_success() {
            return;
        }
        if let Ok(body) = response.text().await {
            if let Err(err) = self.catalog.import_remote(&body) {
                eprintln!("Lumus: catálogo remoto inválido: {err}");
            }
        }
    }

    async fn show_model(
        &self,
        name: &str,
    ) -> Result<(Option<String>, Vec<String>, bool), LlmError> {
        let response = self
            .http
            .post(self.url("/api/show"))
            .timeout(Duration::from_secs(5))
            .json(&serde_json::json!({ "name": name }))
            .send()
            .await
            .map_err(|err| map_reqwest(err, "inspecionar o modelo", &self.base_url))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|err| LlmError::other(err.to_string()))?;
        if !status.is_success() {
            return Err(parse_api_error(status.as_u16(), &body));
        }

        let parsed: ShowResponse =
            serde_json::from_str(&body).map_err(|err| LlmError::other(err.to_string()))?;
        let family = parsed
            .details
            .as_ref()
            .map(|details| details.family.clone())
            .filter(|family| !family.is_empty());
        let vision = is_vision_capability(&parsed);
        Ok((family, parsed.capabilities, vision))
    }

    fn pick_vision_model(
        &self,
        available: &[String],
        requested: Option<String>,
    ) -> Result<String, LlmError> {
        if let Some(name) = requested.filter(|value| !value.trim().is_empty()) {
            return Ok(name);
        }
        for key in ["LUMUS_VISION_MODEL", "LUMUS_LLM_MODEL"] {
            if let Ok(from_env) = std::env::var(key) {
                let name = from_env.trim().to_string();
                if !name.is_empty() {
                    return Ok(name);
                }
            }
        }
        self.catalog
            .installed_vision()
            .into_iter()
            .find(|id| available.iter().any(|installed| installed == id))
            .ok_or_else(LlmError::no_vision)
    }
}

fn consume_sse_line(
    line: &str,
    full: &mut String,
    model_name: &mut String,
    on_chunk: &Channel<String>,
) -> Result<(), LlmError> {
    let Some(data) = line.strip_prefix("data:") else {
        return Ok(());
    };
    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        return Ok(());
    }

    let parsed: StreamChunk =
        serde_json::from_str(data).map_err(|err| LlmError::other(err.to_string()))?;
    if let Some(error) = parsed.error {
        return Err(LlmError::http(500, &error.as_text()));
    }
    if let Some(model) = parsed.model.filter(|value| !value.is_empty()) {
        *model_name = model;
    }
    let Some(text) = parsed
        .choices
        .first()
        .and_then(|choice| choice.delta.as_ref())
        .and_then(|delta| delta.content.as_ref())
        .filter(|content| !content.is_empty())
    else {
        return Ok(());
    };

    full.push_str(text);
    on_chunk
        .send(text.clone())
        .map_err(|err| LlmError::other(err.to_string()))?;
    Ok(())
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

fn is_vision_capability(show: &ShowResponse) -> bool {
    if show
        .capabilities
        .iter()
        .any(|capability| capability.eq_ignore_ascii_case("vision"))
    {
        return true;
    }
    show.modelfile
        .as_deref()
        .map(|file| file.to_ascii_lowercase().contains("projector"))
        .unwrap_or(false)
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
