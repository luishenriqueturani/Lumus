use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;

use crate::catalog::PREFERRED_VISION;
use crate::commands::llm::{LlmClient, LlmError, ModelEntry, PullProgress};
use crate::prefs::{PrefsPatch, PrefsStore, PrefsView};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    pub prefs: PrefsView,
    pub models: Vec<ModelEntry>,
    pub suggested_vision: String,
}

#[tauri::command]
pub fn settings_get(client: State<'_, LlmClient>) -> Result<SettingsSnapshot, LlmError> {
    Ok(snapshot(&client))
}

#[tauri::command]
pub fn settings_set(
    patch: PrefsPatch,
    prefs: State<'_, PrefsStore>,
    client: State<'_, LlmClient>,
) -> Result<SettingsSnapshot, LlmError> {
    prefs
        .apply(patch)
        .map_err(LlmError::from_message)?;
    Ok(snapshot(&client))
}

#[tauri::command]
pub fn llm_set_model(
    id: String,
    role: String,
    client: State<'_, LlmClient>,
) -> Result<SettingsSnapshot, LlmError> {
    client
        .set_active_model(id, role)
        .map_err(LlmError::from_message)?;
    Ok(snapshot(&client))
}

#[tauri::command]
pub async fn llm_pull(
    name: String,
    on_progress: Channel<PullProgress>,
    client: State<'_, LlmClient>,
) -> Result<SettingsSnapshot, LlmError> {
    client.pull(name, on_progress).await?;
    Ok(snapshot(&client))
}

#[tauri::command]
pub fn llm_cancel_pull(client: State<'_, LlmClient>) {
    client.cancel_pull();
}

#[tauri::command]
pub async fn llm_delete(
    name: String,
    client: State<'_, LlmClient>,
) -> Result<SettingsSnapshot, LlmError> {
    client.delete_model(name).await?;
    Ok(snapshot(&client))
}

fn snapshot(client: &LlmClient) -> SettingsSnapshot {
    SettingsSnapshot {
        prefs: client.prefs().snapshot().view(),
        models: client.model_entries(),
        suggested_vision: PREFERRED_VISION.into(),
    }
}
