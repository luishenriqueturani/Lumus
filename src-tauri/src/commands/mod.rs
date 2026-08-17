mod llm;
pub mod screenshot;
pub mod settings;

pub use llm::{ChatImage, ChatReply, LlmClient, LlmError, LlmStatus};
pub use screenshot::{Capture, CaptureError};

use tauri::ipc::Channel;
use tauri::Manager;
use tauri::{AppHandle, State};
use tauri_plugin_notification::NotificationExt;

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
    app: AppHandle,
    client: State<'_, LlmClient>,
) -> Result<ChatReply, LlmError> {
    let result = client.chat(prompt, model, image, on_chunk).await;
    notify_chat(&app, &client, &result);
    result
}

#[tauri::command]
pub fn llm_cancel(client: State<'_, LlmClient>) {
    client.cancel();
}

#[tauri::command]
pub async fn capture_screen(app: AppHandle) -> Result<Capture, CaptureError> {
    screenshot::capture(&app).await
}

fn notify_chat(app: &AppHandle, client: &LlmClient, result: &Result<ChatReply, LlmError>) {
    if !client.prefs().notifications_enabled() {
        return;
    }
    let visible = app
        .get_webview_window("main")
        .and_then(|win| win.is_visible().ok())
        .unwrap_or(true);
    if visible {
        return;
    }

    let body = match result {
        Ok(reply) => {
            let preview: String = reply.text.chars().take(90).collect();
            if preview.is_empty() {
                "Análise concluída.".into()
            } else {
                preview
            }
        }
        Err(err) if err.kind == "cancelled" => return,
        Err(err) => err.message.clone(),
    };

    let _ = app
        .notification()
        .builder()
        .title("Lumus")
        .body(body)
        .show();
}

