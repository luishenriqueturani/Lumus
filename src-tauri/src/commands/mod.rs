mod llm;

pub use llm::{ChatReply, LlmClient, LlmError, LlmStatus};

use tauri::State;

#[tauri::command]
pub async fn llm_status(client: State<'_, LlmClient>) -> Result<LlmStatus, LlmError> {
    client.status().await
}

#[tauri::command]
pub async fn llm_chat(
    prompt: String,
    model: Option<String>,
    client: State<'_, LlmClient>,
) -> Result<ChatReply, LlmError> {
    client.chat(prompt, model).await
}
