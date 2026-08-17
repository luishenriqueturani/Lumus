mod commands;
mod hotkey;
mod overlay;
mod tray;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(hotkey::plugin())
        .manage(commands::LlmClient::from_env())
        .manage(hotkey::Hotkeys::default())
        .setup(|app| {
            tray::install(app)?;
            hotkey::register(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::llm_status,
            commands::llm_chat,
            commands::capture_screen,
            hotkey::hotkey_status,
            hotkey::set_capture_hotkey
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Lumus");
}
