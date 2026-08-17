use std::fs;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

use crate::commands::screenshot;
use crate::overlay;

pub const OVERLAY: &str = "ctrl+alt+l";
pub const CAPTURE_DEFAULT: &str = "ctrl+alt+s";

const COPILOT_CANDIDATES: &[&str] = &["super+shift+f23", "meta+shift+f23"];
const PREFS_FILE: &str = "hotkeys.json";
const EVENT_STARTED: &str = "screenshot-started";
const EVENT_CAPTURED: &str = "screenshot-captured";
const EVENT_ERROR: &str = "screenshot-error";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyStatus {
    pub overlay: String,
    pub overlay_label: String,
    pub capture: String,
    pub capture_label: String,
    pub capture_default: String,
    pub capture_registered: bool,
    pub capture_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyError {
    pub kind: String,
    pub message: String,
    pub hint: Option<String>,
}

impl HotkeyError {
    fn invalid(message: impl Into<String>, hint: Option<String>) -> Self {
        Self {
            kind: "invalid".into(),
            message: message.into(),
            hint,
        }
    }

    fn reserved(message: impl Into<String>) -> Self {
        Self {
            kind: "reserved".into(),
            message: message.into(),
            hint: Some("O overlay usa Ctrl+Alt+L (e a tecla Copilot, se o sistema entregar).".into()),
        }
    }

    fn conflict(message: impl Into<String>, hint: Option<String>) -> Self {
        Self {
            kind: "conflict".into(),
            message: message.into(),
            hint,
        }
    }

    fn other(message: impl Into<String>) -> Self {
        Self {
            kind: "other".into(),
            message: message.into(),
            hint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HotkeyPrefs {
    capture: String,
}

pub struct Hotkeys {
    inner: Mutex<Inner>,
}

struct Inner {
    capture: String,
    capture_registered: bool,
    last_error: Option<String>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                capture: CAPTURE_DEFAULT.into(),
                capture_registered: false,
                last_error: None,
            }),
        }
    }
}

pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            if is_overlay_shortcut(shortcut) {
                overlay::toggle(app);
                return;
            }
            if is_capture_shortcut(app, shortcut) {
                start_capture(app);
            }
        })
        .build()
}

pub fn register<R: Runtime>(app: &AppHandle<R>) {
    let shortcuts = app.global_shortcut();

    if let Err(err) = shortcuts.register(OVERLAY) {
        eprintln!("Lumus: falha ao registrar {OVERLAY}: {err}");
    }

    for candidate in COPILOT_CANDIDATES {
        match shortcuts.register(*candidate) {
            Ok(()) => break,
            Err(err) => {
                eprintln!("Lumus: não registrou atalho Copilot `{candidate}`: {err}");
            }
        }
    }

    let capture = load_capture_pref(app);
    if let Err(err) = apply_capture(app, &capture, false) {
        eprintln!("Lumus: atalho de captura: {}", err.message);
    }
}

#[tauri::command]
pub fn hotkey_status(state: State<'_, Hotkeys>) -> Result<HotkeyStatus, HotkeyError> {
    Ok(status_from(&state))
}

#[tauri::command]
pub fn set_capture_hotkey(
    app: AppHandle,
    shortcut: String,
) -> Result<HotkeyStatus, HotkeyError> {
    let spec = shortcut.trim();
    let spec = if spec.is_empty() {
        CAPTURE_DEFAULT
    } else {
        spec
    };
    apply_capture(&app, spec, true)?;
    let state = app.state::<Hotkeys>();
    Ok(status_from(&state))
}

fn status_from(state: &Hotkeys) -> HotkeyStatus {
    let inner = state.inner.lock().expect("hotkeys");
    let default_canon = CAPTURE_DEFAULT
        .parse::<Shortcut>()
        .map(|parsed| canonical_spec(&parsed))
        .unwrap_or_else(|_| CAPTURE_DEFAULT.into());
    HotkeyStatus {
        overlay: OVERLAY.into(),
        overlay_label: label(OVERLAY),
        capture: inner.capture.clone(),
        capture_label: label(&inner.capture),
        capture_default: default_canon,
        capture_registered: inner.capture_registered,
        capture_error: inner.last_error.clone(),
    }
}

fn apply_capture<R: Runtime>(
    app: &AppHandle<R>,
    spec: &str,
    persist: bool,
) -> Result<(), HotkeyError> {
    let parsed = parse_capture(spec)?;
    let canonical = canonical_spec(&parsed);

    if reserved_shortcuts()
        .iter()
        .any(|reserved| reserved.id() == parsed.id())
    {
        return Err(HotkeyError::reserved(
            "Esse atalho já abre ou fecha o overlay.",
        ));
    }

    let current = with_hotkeys(app, |inner| inner.capture.clone())
        .unwrap_or_else(|_| CAPTURE_DEFAULT.into());

    let shortcuts = app.global_shortcut();
    if current == canonical && shortcuts.is_registered(canonical.as_str()) {
        with_hotkeys(app, |inner| {
            inner.capture = canonical;
            inner.capture_registered = true;
            inner.last_error = None;
        })?;
        return Ok(());
    }

    if current != canonical && shortcuts.is_registered(current.as_str()) {
        let _ = shortcuts.unregister(current.as_str());
    }

    match shortcuts.register(canonical.as_str()) {
        Ok(()) => {
            with_hotkeys(app, |inner| {
                inner.capture = canonical.clone();
                inner.capture_registered = true;
                inner.last_error = None;
            })?;
            if persist {
                save_capture_pref(app, &canonical);
            }
            Ok(())
        }
        Err(err) => {
            let text = err.to_string();
            if current != canonical {
                let _ = shortcuts.register(current.as_str());
            }
            with_hotkeys(app, |inner| {
                inner.capture_registered = shortcuts.is_registered(current.as_str());
                inner.last_error = Some(text.clone());
            })?;
            Err(HotkeyError::conflict(
                format!("Não foi possível registrar `{canonical}`."),
                Some(format!(
                    "{text}. Outro app ou o próprio ambiente já pode estar usando esse atalho."
                )),
            ))
        }
    }
}

fn with_hotkeys<R, T, F>(app: &AppHandle<R>, f: F) -> Result<T, HotkeyError>
where
    R: Runtime,
    F: FnOnce(&mut Inner) -> T,
{
    let state = app.state::<Hotkeys>();
    let mut inner = state
        .inner
        .lock()
        .map_err(|_| HotkeyError::other("Estado dos atalhos ocupado."))?;
    Ok(f(&mut inner))
}

fn parse_capture(spec: &str) -> Result<Shortcut, HotkeyError> {
    let parsed = match spec.parse::<Shortcut>() {
        Ok(parsed) => parsed,
        Err(err) => {
            return Err(HotkeyError::invalid(
                format!("Atalho inválido: {spec}"),
                Some(err.to_string()),
            ));
        }
    };

    let no_mods = parsed.mods.is_empty();
    if no_mods && parsed.key != Code::PrintScreen {
        return Err(HotkeyError::invalid(
            "Use um modificador (Ctrl, Alt ou Super) junto com a tecla.",
            Some("Atalhos globais sem modificador roubam a tecla de todos os apps.".into()),
        ));
    }

    Ok(parsed)
}

fn canonical_spec(shortcut: &Shortcut) -> String {
    shortcut.into_string()
        .replace("control+", "ctrl+")
        .replace("Key", "")
        .to_ascii_lowercase()
}

fn reserved_shortcuts() -> Vec<Shortcut> {
    std::iter::once(OVERLAY)
        .chain(COPILOT_CANDIDATES.iter().copied())
        .filter_map(|spec| spec.parse().ok())
        .collect()
}

fn is_overlay_shortcut(shortcut: &Shortcut) -> bool {
    reserved_shortcuts()
        .iter()
        .any(|reserved| reserved.id() == shortcut.id())
}

fn is_capture_shortcut<R: Runtime>(app: &AppHandle<R>, shortcut: &Shortcut) -> bool {
    let Some(state) = app.try_state::<Hotkeys>() else {
        return false;
    };
    let Ok(inner) = state.inner.lock() else {
        return false;
    };
    inner
        .capture
        .parse::<Shortcut>()
        .map(|parsed| parsed.id() == shortcut.id())
        .unwrap_or(false)
}

fn start_capture<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app.emit(EVENT_STARTED, ());
        match screenshot::capture_and_show(&app).await {
            Ok(shot) => {
                let _ = app.emit(EVENT_CAPTURED, shot);
            }
            Err(err) => {
                let _ = app.emit(EVENT_ERROR, err);
            }
        }
    });
}

fn prefs_path<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    Some(dir.join(PREFS_FILE))
}

fn load_capture_pref<R: Runtime>(app: &AppHandle<R>) -> String {
    let Some(path) = prefs_path(app) else {
        return CAPTURE_DEFAULT.into();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return CAPTURE_DEFAULT.into();
    };
    serde_json::from_str::<HotkeyPrefs>(&raw)
        .ok()
        .map(|prefs| prefs.capture)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| CAPTURE_DEFAULT.into())
}

fn save_capture_pref<R: Runtime>(app: &AppHandle<R>, capture: &str) {
    let Some(path) = prefs_path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let payload = HotkeyPrefs {
        capture: capture.into(),
    };
    if let Ok(raw) = serde_json::to_string_pretty(&payload) {
        let _ = fs::write(path, raw);
    }
}

fn label(spec: &str) -> String {
    spec.split('+')
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "Ctrl".into(),
            "alt" | "option" => "Alt".into(),
            "shift" => "Shift".into(),
            "super" | "meta" | "cmd" | "command" => "Super".into(),
            "printscreen" => "PrintScreen".into(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => other.to_string(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}
