mod catalog;
mod commands;
mod hotkey;
mod overlay;
mod prefs;
mod tray;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let prefs = prefs::PrefsStore::default();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(hotkey::plugin())
        .manage(prefs.clone())
        .manage(commands::LlmClient::new(prefs))
        .manage(hotkey::Hotkeys::default())
        .setup(|app| {
            tray::install(app)?;
            hotkey::register(app.handle());
            if let Ok(dir) = app.path().app_config_dir() {
                app.state::<prefs::PrefsStore>()
                    .load(prefs::prefs_path(&dir));
            }
            if let Ok(dir) = app.path().app_data_dir() {
                if let Err(err) = app
                    .state::<commands::LlmClient>()
                    .attach_catalog(catalog::catalog_path(&dir))
                {
                    eprintln!("Lumus: catálogo de modelos: {err}");
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::llm_status,
            commands::llm_chat,
            commands::llm_cancel,
            commands::settings::llm_pull,
            commands::settings::llm_cancel_pull,
            commands::settings::llm_delete,
            commands::settings::llm_set_model,
            commands::settings::settings_get,
            commands::settings::settings_set,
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
