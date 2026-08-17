mod llm;
pub mod screenshot;

pub use llm::{ChatImage, ChatReply, LlmClient, LlmError, LlmStatus};
pub use screenshot::{Capture, CaptureError};

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn llm_status(client: State<'_, LlmClient>) -> Result<LlmStatus, LlmError> {
    client.status().await
}

#[tauri::command]
pub async fn llm_chat(
    prompt: String,
    model: Option<String>,
    image: Option<ChatImage>,
    on_chunk: Channel<String>,
    client: State<'_, LlmClient>,
) -> Result<ChatReply, LlmError> {
    client.chat(prompt, model, image, on_chunk).await
}

#[tauri::command]
pub async fn capture_screen(app: AppHandle) -> Result<Capture, CaptureError> {
    screenshot::capture(&app).await
}
