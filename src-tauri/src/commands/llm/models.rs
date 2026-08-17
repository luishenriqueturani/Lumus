use tauri::ipc::Channel;

use crate::catalog::PREFERRED_VISION;

use super::error::LlmError;
use super::http::{
    consume_pull_line, each_line, ensure_stream, json_ok, send, DELETE_TIMEOUT, PING_TIMEOUT,
    PULL_TIMEOUT, SHOW_TIMEOUT,
};
use super::protocol::{require_name, ShowResponse};
use super::types::{ModelEntry, PullProgress};
use super::LlmClient;

const REMOTE_CATALOG_STALE_SECS: i64 = 24 * 60 * 60;

impl LlmClient {
    pub fn model_entries(&self) -> Vec<ModelEntry> {
        let prefs = self.prefs.snapshot();
        let active_vision = prefs
            .vision_model
            .clone()
            .or_else(|| self.catalog.installed_vision().into_iter().next());
        let active_chat = prefs.chat_model.clone();
        let mut entries: Vec<ModelEntry> = self
            .catalog
            .entries()
            .into_iter()
            .map(|entry| ModelEntry::from_catalog(entry, &active_vision, &active_chat))
            .collect();
        if !entries.iter().any(|entry| entry.id == PREFERRED_VISION) {
            entries.insert(0, ModelEntry::suggested(PREFERRED_VISION));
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
    ) -> Result<(), LlmError> {
        let name = require_name(name, "Informe o modelo para baixar.")?;
        self.pull_cancel
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let local = self.prefs.snapshot().local_base();
        let request = self
            .http
            .post(format!("{local}/api/pull"))
            .timeout(PULL_TIMEOUT)
            .json(&serde_json::json!({ "model": name, "stream": true }));
        let response = ensure_stream(send(request, "baixar o modelo", &local).await?).await?;
        each_line(
            response,
            || self.throw_if_pull_cancelled(),
            |line| consume_pull_line(line, &on_progress),
            "baixar o modelo",
            &local,
        )
        .await?;
        let _ = on_progress.send(PullProgress {
            status: "success".into(),
            completed: None,
            total: None,
            done: true,
        });

        self.sync_local_catalog(&local).await?;
        if self.prefs.snapshot().vision_model.is_none() && name.contains("vl") {
            let _ = self.set_active_model(name, "vision".into());
        }
        Ok(())
    }

    pub async fn delete_model(&self, name: String) -> Result<(), LlmError> {
        let name = require_name(name, "Informe o modelo para remover.")?;
        let local = self.prefs.snapshot().local_base();
        let request = self
            .http
            .delete(format!("{local}/api/delete"))
            .timeout(DELETE_TIMEOUT)
            .json(&serde_json::json!({ "model": name }));
        super::http::read_body(send(request, "remover o modelo", &local).await?).await?;

        let prefs = self.prefs.snapshot();
        if prefs.vision_model.as_deref() == Some(name.as_str()) {
            let _ = self.prefs.set_vision_model(None);
        }
        if prefs.chat_model.as_deref() == Some(name.as_str()) {
            let _ = self.prefs.set_chat_model(None);
        }
        let _ = self.sync_local_catalog(&local).await;
        Ok(())
    }

    pub(super) async fn refresh_catalog(&self, installed: &[String]) {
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
                Err(err) => eprintln!("Lumus: não inspecionou {id}: {}", err.message),
            }
        }
        if let Err(err) = self.catalog.mark_installed(installed) {
            eprintln!("Lumus: catálogo installed: {err}");
        }
    }

    async fn sync_local_catalog(&self, local: &str) -> Result<(), LlmError> {
        let models = self.list_models_at(local, false).await?;
        self.refresh_catalog(&models).await;
        Ok(())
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
        let request = self.http.get(&url).timeout(PING_TIMEOUT);
        let Ok(response) = send(request, "catálogo remoto", &url).await else {
            return;
        };
        let Ok(body) = super::http::read_body(response).await else {
            return;
        };
        if let Err(err) = self.catalog.import_remote(&body) {
            eprintln!("Lumus: catálogo remoto inválido: {err}");
        }
    }

    async fn show_model(
        &self,
        name: &str,
    ) -> Result<(Option<String>, Vec<String>, bool), LlmError> {
        let local = self.prefs.snapshot().local_base();
        let request = self
            .http
            .post(format!("{local}/api/show"))
            .timeout(SHOW_TIMEOUT)
            .json(&serde_json::json!({ "name": name }));
        let parsed: ShowResponse = json_ok(send(request, "inspecionar o modelo", &local).await?).await?;
        Ok((parsed.family(), parsed.capabilities.clone(), parsed.is_vision()))
    }
}
