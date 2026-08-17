use tauri::ipc::Channel;

use super::error::LlmError;
use super::http::{
    consume_sse_line, each_line, json_ok, send, with_auth, CHAT_TIMEOUT, PING_TIMEOUT,
};
use super::protocol::{
    env_model, first_available, user_message, MessageContent, ModelsResponse,
};
use super::types::{ChatImage, ChatReply, LlmStatus};
use super::LlmClient;

const DEFAULT_VISION_PROMPT: &str =
    "Analise esta captura no contexto de estudo: explique o conteúdo, destaque o essencial e sugira o próximo passo.";

impl LlmClient {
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
        Ok(LlmStatus {
            online: true,
            base_url: local,
            vision_ready: vision_model.is_some(),
            vision_model,
            vision_models: self.catalog.installed_vision(),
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
        self.cancel.store(false, std::sync::atomic::Ordering::SeqCst);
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
        let use_cloud = prefs.using_cloud() && !has_image;
        let base = if use_cloud {
            prefs.chat_base()
        } else {
            prefs.local_base()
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

        let content = match image.filter(|img| !img.base64.is_empty()) {
            Some(image) => image.into_content(prompt),
            None => MessageContent::Text(prompt),
        };
        let payload = user_message(model.clone(), content);
        let mut request = self
            .http
            .post(format!("{base}/v1/chat/completions"))
            .timeout(CHAT_TIMEOUT)
            .json(&payload);
        if use_cloud {
            request = with_auth(request, &prefs.cloud_api_key);
        }
        let response = send(request, "gerar texto", &base).await?;
        self.throw_if_cancelled()?;
        let response = super::http::ensure_stream(response).await?;

        let mut full = String::new();
        let mut model_name = model;
        each_line(
            response,
            || self.throw_if_cancelled(),
            |line| consume_sse_line(line, &mut full, &mut model_name, &on_chunk),
            "gerar texto",
            &base,
        )
        .await?;

        let text = full.trim().to_string();
        if text.is_empty() {
            return Err(LlmError::other("O modelo devolveu uma resposta vazia."));
        }
        Ok(ChatReply {
            model: model_name,
            text,
        })
    }

    pub(super) async fn list_models_at(
        &self,
        base: &str,
        cloud: bool,
    ) -> Result<Vec<String>, LlmError> {
        let mut request = self
            .http
            .get(format!("{base}/v1/models"))
            .timeout(PING_TIMEOUT);
        if cloud {
            request = with_auth(request, &self.prefs.snapshot().cloud_api_key);
        }
        let parsed: ModelsResponse =
            json_ok(send(request, "verificar o status", base).await?).await?;
        Ok(parsed
            .data
            .unwrap_or_default()
            .into_iter()
            .map(|model| model.id)
            .filter(|id| !id.is_empty())
            .collect())
    }

    fn pick_vision_model(
        &self,
        available: &[String],
        requested: Option<String>,
    ) -> Result<String, LlmError> {
        if let Some(name) = nonempty(requested) {
            return Ok(name);
        }
        let prefs = self.prefs.snapshot();
        let from_env = env_model(&["LUMUS_VISION_MODEL", "LUMUS_LLM_MODEL"]);
        let installed = self.catalog.installed_vision();
        first_available(
            available,
            prefs
                .vision_model
                .iter()
                .chain(from_env.iter())
                .chain(installed.iter())
                .map(String::as_str),
        )
        .ok_or_else(LlmError::no_vision)
    }

    fn pick_chat_model(
        &self,
        available: &[String],
        requested: Option<String>,
    ) -> Result<String, LlmError> {
        if let Some(name) = nonempty(requested) {
            return Ok(name);
        }
        let prefs = self.prefs.snapshot();
        let from_env = env_model(&["LUMUS_LLM_MODEL"]);
        first_available(
            available,
            prefs
                .chat_model
                .iter()
                .chain(from_env.iter())
                .chain(available.iter())
                .map(String::as_str),
        )
        .ok_or_else(LlmError::no_models)
    }
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.map(|name| name.trim().to_string()).filter(|name| !name.is_empty())
}
