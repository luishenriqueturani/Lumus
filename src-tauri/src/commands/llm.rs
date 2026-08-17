use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::catalog::{CatalogEntry, ModelCatalog, PREFERRED_VISION};
use crate::prefs::PrefsStore;

const PING_TIMEOUT: Duration = Duration::from_secs(2);
const CHAT_TIMEOUT: Duration = Duration::from_secs(90);
const PULL_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const DEFAULT_VISION_PROMPT: &str = "Analise esta captura no contexto de estudo: explique o conteúdo, destaque o essencial e sugira o próximo passo.";
const REMOTE_CATALOG_STALE_SECS: i64 = 24 * 60 * 60;

#[derive(Clone)]
pub struct LlmClient {
    http: Client,
    prefs: PrefsStore,
    catalog: Arc<ModelCatalog>,
    cancel: Arc<AtomicBool>,
    pull_cancel: Arc<AtomicBool>,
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
    fn from_catalog(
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

    pub(crate) fn from_message(message: String) -> Self {
        Self::other(message)
    }
}

impl LlmClient {
    pub fn new(prefs: PrefsStore) -> Self {
        let http = Client::builder()
            .connect_timeout(PING_TIMEOUT)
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

    fn throw_if_cancelled(&self) -> Result<(), LlmError> {
        if self.cancel.load(Ordering::SeqCst) {
            Err(LlmError::cancelled())
        } else {
            Ok(())
        }
    }

    pub fn cancel_pull(&self) {
        self.pull_cancel.store(true, Ordering::SeqCst);
    }

    fn throw_if_pull_cancelled(&self) -> Result<(), LlmError> {
        if self.pull_cancel.load(Ordering::SeqCst) {
            Err(LlmError::cancelled())
        } else {
            Ok(())
        }
    }

    pub async fn status(&self) -> Result<LlmStatus, LlmError> {
        let prefs = self.prefs.snapshot();
        let local = prefs.local_base();
        let (models, local_ok) = match self.list_models_at(&local, false).await {
            Ok(models) => (models, true),
            Err(err) if prefs.using_cloud() => (
                self.list_models_at(&prefs.chat_base(), true)
                    .await
                    .map_err(|_| err)?,
                false,
            ),
            Err(err) => return Err(err),
        };
        if local_ok {
            self.refresh_catalog(&models).await;
        }
        let vision_model = self.pick_vision_model(&models, None).ok();
        let vision_models = self.catalog.installed_vision();
        Ok(LlmStatus {
            online: true,
            base_url: local,
            vision_ready: vision_model.is_some(),
            vision_model,
            vision_models,
            preferred_vision: prefs
                .vision_model
                .clone()
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| self.catalog.preferred_vision()),
            using_cloud: prefs.using_cloud(),
            notifications: prefs.notifications,
            chat_model: prefs.chat_model.clone(),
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

        let prefs = self.prefs.snapshot();
        let local = prefs.local_base();
        let use_cloud = prefs.using_cloud() && !has_image;
        let base = if use_cloud {
            prefs.chat_base()
        } else {
            local
        };

        let models = self.list_models_at(&base, use_cloud).await?;
        self.throw_if_cancelled()?;
        if !use_cloud {
            self.refresh_catalog(&models).await;
        }
        self.throw_if_cancelled()?;
        let model = if has_image {
            self.pick_vision_model(&models, model)?
        } else {
            self.pick_chat_model(&models, model)?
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

        let payload = ChatRequest {
            model: model.clone(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content,
            }],
            stream: true,
        };

        let mut request = self
            .http
            .post(format!("{base}/v1/chat/completions"))
            .timeout(CHAT_TIMEOUT)
            .json(&payload);
        if use_cloud {
            request = self.with_cloud_auth(request);
        }
        let response = request
            .send()
            .await
            .map_err(|err| map_reqwest(err, "gerar texto", &base))?;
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
            let bytes = item.map_err(|err| map_reqwest(err, "gerar texto", &base))?;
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

    async fn list_models_at(&self, base: &str, cloud: bool) -> Result<Vec<String>, LlmError> {
        let mut request = self.http.get(format!("{base}/v1/models")).timeout(PING_TIMEOUT);
        if cloud {
            request = self.with_cloud_auth(request);
        }
        let response = request
            .send()
            .await
            .map_err(|err| map_reqwest(err, "verificar o status", base))?;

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

    fn with_cloud_auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let key = self.prefs.snapshot().cloud_api_key;
        let key = key.trim();
        if key.is_empty() {
            request
        } else {
            request.bearer_auth(key)
        }
    }

    fn local_url(&self, path: &str) -> String {
        format!("{}{path}", self.prefs.snapshot().local_base())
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
            .post(self.local_url("/api/show"))
            .timeout(Duration::from_secs(5))
            .json(&serde_json::json!({ "name": name }))
            .send()
            .await
            .map_err(|err| map_reqwest(err, "inspecionar o modelo", &self.prefs.snapshot().local_base()))?;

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
        if let Some(name) = self
            .prefs
            .snapshot()
            .vision_model
            .filter(|value| available.iter().any(|installed| installed == value))
        {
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

    fn pick_chat_model(
        &self,
        available: &[String],
        requested: Option<String>,
    ) -> Result<String, LlmError> {
        if let Some(name) = requested.filter(|value| !value.trim().is_empty()) {
            return Ok(name);
        }
        if let Some(name) = self
            .prefs
            .snapshot()
            .chat_model
            .filter(|value| available.iter().any(|installed| installed == value))
        {
            return Ok(name);
        }
        pick_model(available, None)
    }

    pub fn model_entries(&self) -> Vec<ModelEntry> {
        let prefs = self.prefs.snapshot();
        let active_vision = prefs.vision_model.clone().or_else(|| {
            self.catalog
                .installed_vision()
                .into_iter()
                .next()
        });
        let active_chat = prefs.chat_model.clone();
        let mut entries: Vec<ModelEntry> = self
            .catalog
            .entries()
            .into_iter()
            .map(|entry| ModelEntry::from_catalog(entry, &active_vision, &active_chat))
            .collect();
        if !entries.iter().any(|entry| entry.id == PREFERRED_VISION) {
            entries.insert(
                0,
                ModelEntry {
                    id: PREFERRED_VISION.into(),
                    family: None,
                    vision: true,
                    installed: false,
                    preferred: true,
                    active_vision: false,
                    active_chat: false,
                },
            );
        }
        entries
    }

    pub fn set_active_model(&self, id: String, role: String) -> Result<(), String> {
        let id = id.trim().to_string();
        if id.is_empty() {
            return Err("Informe o modelo.".into());
        }
        match role.as_str() {
            "vision" => {
                let _ = self.catalog.set_preferred(&id);
                self.prefs.set_vision_model(Some(id))?;
            }
            "chat" => {
                self.prefs.set_chat_model(Some(id))?;
            }
            other => return Err(format!("Papel desconhecido: {other}")),
        }
        Ok(())
    }

    pub async fn pull(
        &self,
        name: String,
        on_progress: Channel<PullProgress>,
    ) -> Result<Vec<ModelEntry>, LlmError> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(LlmError::other("Informe o modelo para baixar."));
        }
        self.pull_cancel.store(false, Ordering::SeqCst);
        let local = self.prefs.snapshot().local_base();
        let response = self
            .http
            .post(format!("{local}/api/pull"))
            .timeout(PULL_TIMEOUT)
            .json(&serde_json::json!({ "model": name, "stream": true }))
            .send()
            .await
            .map_err(|err| map_reqwest(err, "baixar o modelo", &local))?;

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
        while let Some(item) = stream.next().await {
            self.throw_if_pull_cancelled()?;
            let bytes = item.map_err(|err| map_reqwest(err, "baixar o modelo", &local))?;
            buffer.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(idx) = buffer.find('\n') {
                self.throw_if_pull_cancelled()?;
                let line = buffer[..idx].trim().to_string();
                buffer.drain(..=idx);
                if line.is_empty() {
                    continue;
                }
                consume_pull_line(&line, &on_progress)?;
            }
        }
        if !buffer.trim().is_empty() {
            consume_pull_line(buffer.trim(), &on_progress)?;
        }

        let _ = on_progress.send(PullProgress {
            status: "success".into(),
            completed: None,
            total: None,
            done: true,
        });

        let models = self.list_models_at(&local, false).await?;
        self.refresh_catalog(&models).await;
        if self.prefs.snapshot().vision_model.is_none() && name.contains("vl") {
            let _ = self.set_active_model(name, "vision".into());
        }
        Ok(self.model_entries())
    }

    pub async fn delete_model(&self, name: String) -> Result<Vec<ModelEntry>, LlmError> {
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(LlmError::other("Informe o modelo para remover."));
        }
        let local = self.prefs.snapshot().local_base();
        let response = self
            .http
            .delete(format!("{local}/api/delete"))
            .timeout(Duration::from_secs(30))
            .json(&serde_json::json!({ "model": name }))
            .send()
            .await
            .map_err(|err| map_reqwest(err, "remover o modelo", &local))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .map_err(|err| LlmError::other(err.to_string()))?;
            return Err(parse_api_error(status.as_u16(), &body));
        }

        let prefs = self.prefs.snapshot();
        if prefs.vision_model.as_deref() == Some(name.as_str()) {
            let _ = self.prefs.set_vision_model(None);
        }
        if prefs.chat_model.as_deref() == Some(name.as_str()) {
            let _ = self.prefs.set_chat_model(None);
        }

        let models = self.list_models_at(&local, false).await.unwrap_or_default();
        self.refresh_catalog(&models).await;
        Ok(self.model_entries())
    }
}

#[derive(Debug, Deserialize)]
struct PullLine {
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    completed: Option<u64>,
    #[serde(default)]
    total: Option<u64>,
}

fn consume_pull_line(line: &str, on_progress: &Channel<PullProgress>) -> Result<(), LlmError> {
    let parsed: PullLine =
        serde_json::from_str(line).map_err(|err| LlmError::other(err.to_string()))?;
    if let Some(error) = parsed.error.filter(|value| !value.is_empty()) {
        return Err(LlmError::http(500, &error));
    }
    let status = parsed.status.unwrap_or_else(|| "baixando".into());
    on_progress
        .send(PullProgress {
            status,
            completed: parsed.completed,
            total: parsed.total,
            done: false,
        })
        .map_err(|err| LlmError::other(err.to_string()))?;
    Ok(())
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
