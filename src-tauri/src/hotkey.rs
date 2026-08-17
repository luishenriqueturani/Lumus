use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::overlay;

/// Atalho principal do overlay.
const PRIMARY: &str = "ctrl+alt+l";

/// A tecla Copilot, em muitos teclados, chega no Linux como Super+Shift+F23.
const COPILOT_CANDIDATES: &[&str] = &["super+shift+f23", "meta+shift+f23"];

pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                overlay::toggle(app);
            }
        })
        .build()
}

pub fn register<R: Runtime>(app: &AppHandle<R>) {
    let shortcuts = app.global_shortcut();

    if let Err(err) = shortcuts.register(PRIMARY) {
        eprintln!("Lumus: falha ao registrar {PRIMARY}: {err}");
    }

    for candidate in COPILOT_CANDIDATES {
        match shortcuts.register(*candidate) {
            Ok(()) => break,
            Err(err) => {
                eprintln!("Lumus: não registrou atalho Copilot `{candidate}`: {err}");
            }
        }
    }
}
