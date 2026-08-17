use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub mime: String,
    pub base64: String,
    pub source: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureError {
    pub kind: String,
    pub message: String,
    pub hint: Option<String>,
}

impl CaptureError {
    fn cancelled() -> Self {
        Self {
            kind: "cancelled".into(),
            message: "Captura cancelada.".into(),
            hint: None,
        }
    }

    fn other(message: impl Into<String>, hint: Option<String>) -> Self {
        Self {
            kind: "other".into(),
            message: message.into(),
            hint,
        }
    }
}

static CAPTURE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct CaptureGuard;

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        CAPTURE_IN_FLIGHT.store(false, Ordering::SeqCst);
    }
}

pub async fn capture<R: Runtime>(app: &AppHandle<R>) -> Result<Capture, CaptureError> {
    capture_inner_ui(app, false).await
}

pub async fn capture_and_show<R: Runtime>(app: &AppHandle<R>) -> Result<Capture, CaptureError> {
    capture_inner_ui(app, true).await
}

async fn capture_inner_ui<R: Runtime>(
    app: &AppHandle<R>,
    always_show: bool,
) -> Result<Capture, CaptureError> {
    if CAPTURE_IN_FLIGHT
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(CaptureError::other(
            "Já existe uma captura em andamento.",
            None,
        ));
    }
    let _guard = CaptureGuard;

    let window = app.get_webview_window("main");
    let was_visible = window
        .as_ref()
        .and_then(|win| win.is_visible().ok())
        .unwrap_or(false);

    if was_visible {
        if let Some(win) = &window {
            let _ = win.hide();
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let result = capture_inner().await;

    if always_show || was_visible {
        crate::overlay::show(app);
    }

    result
}

async fn capture_inner() -> Result<Capture, CaptureError> {
    match capture_portal().await {
        Ok(path) => encode_file(path, "portal", true).await,
        Err(portal_err) => {
            match capture_cli().await {
                Ok((path, source)) => encode_file(path, source, true).await,
                Err(cli_err) => Err(CaptureError::other(
                    "Não foi possível capturar a tela.",
                    Some(format!(
                        "Portal: {}. CLI: {}. Instale xdg-desktop-portal (Plasma/GNOME) ou grim/spectacle.",
                        portal_err.message, cli_err.message
                    )),
                )),
            }
        }
    }
}

async fn capture_portal() -> Result<PathBuf, CaptureError> {
    #[cfg(not(target_os = "linux"))]
    {
        return Err(CaptureError::other(
            "O portal de screenshot só está implementado no Linux.",
            None,
        ));
    }

    #[cfg(target_os = "linux")]
    {
        use ashpd::desktop::screenshot::Screenshot;

        let fut = async {
            let request = Screenshot::request()
                .interactive(false)
                .modal(false)
                .send()
                .await
                .map_err(map_portal)?;
            let response = request.response().map_err(map_portal)?;
            path_from_uri(response.uri().as_str())
        };

        tokio::time::timeout(Duration::from_secs(8), fut)
            .await
            .map_err(|_| {
                CaptureError::other(
                    "O portal de screenshot não respondeu a tempo.",
                    Some("Confira xdg-desktop-portal e o backend Plasma/GNOME.".into()),
                )
            })?
    }
}

async fn capture_cli() -> Result<(PathBuf, &'static str), CaptureError> {
    let path = temp_png();
    tokio::task::spawn_blocking(move || {
        let candidates: &[(&str, &[&str], &str)] = &[
            ("grim", &["-t", "png"], "grim"),
            (
                "spectacle",
                &["--background", "--noninteractive", "--output"],
                "spectacle",
            ),
            ("gnome-screenshot", &["-f"], "gnome-screenshot"),
        ];

        let mut last = CaptureError::other(
            "Nenhuma ferramenta CLI de screenshot foi encontrada.",
            Some("Instale grim, spectacle ou gnome-screenshot, ou use o portal XDG.".into()),
        );

        for (bin, prefix, source) in candidates {
            if !command_exists(bin) {
                last = CaptureError::other(format!("Comando `{bin}` não encontrado."), None);
                continue;
            }

            let out_path = path.to_str().unwrap_or("/tmp/lumus-screenshot.png");
            let mut args: Vec<&str> = prefix.to_vec();
            args.push(out_path);
            let output = Command::new(bin).args(&args).output();
            match output {
                Ok(out) if out.status.success() && file_ready(&path) => {
                    return Ok((path, *source));
                }
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    last = CaptureError::other(
                        format!("`{bin}` falhou."),
                        Some(stderr.trim().chars().take(200).collect()),
                    );
                }
                Err(err) => {
                    last = CaptureError::other(err.to_string(), None);
                }
            }
        }

        Err(last)
    })
    .await
    .map_err(|err| CaptureError::other(err.to_string(), None))?
}

async fn encode_file(path: PathBuf, source: &str, cleanup: bool) -> Result<Capture, CaptureError> {
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|err| CaptureError::other(err.to_string(), None))?;

    if cleanup {
        let _ = tokio::fs::remove_file(&path).await;
    }

    if bytes.is_empty() {
        return Err(CaptureError::other("A captura veio vazia.", None));
    }

    Ok(Capture {
        mime: mime_of(&bytes).into(),
        base64: STANDARD.encode(&bytes),
        source: source.into(),
        bytes: bytes.len(),
    })
}

fn path_from_uri(uri: &str) -> Result<PathBuf, CaptureError> {
    let parsed = url::Url::parse(uri)
        .map_err(|err| CaptureError::other(err.to_string(), None))?;
    parsed
        .to_file_path()
        .map_err(|_| CaptureError::other(format!("URI inválida: {uri}"), None))
}

fn temp_png() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("lumus-{nanos}.png"))
}

fn command_exists(bin: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {bin} >/dev/null")])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn file_ready(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > 0)
        .unwrap_or(false)
}

fn mime_of(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

#[cfg(target_os = "linux")]
fn map_portal(err: ashpd::Error) -> CaptureError {
    let text = err.to_string();
    if text.to_ascii_lowercase().contains("cancel") {
        CaptureError::cancelled()
    } else {
        CaptureError::other(text, None)
    }
}
