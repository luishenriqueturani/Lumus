use serde::Deserialize;

use crate::catalog::PREFERRED_VISION;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmError {
    pub kind: String,
    pub message: String,
    pub hint: Option<String>,
}

impl LlmError {
    pub(crate) fn offline(base_url: &str) -> Self {
        Self {
            kind: "offline".into(),
            message: "O runtime local não está respondendo.".into(),
            hint: Some(format!(
                "Inicie o Ollama (`sudo systemctl start ollama`) e confira {base_url}."
            )),
        }
    }

    pub(crate) fn timeout(action: &str) -> Self {
        Self {
            kind: "timeout".into(),
            message: format!("O runtime local demorou demais para {action}."),
            hint: Some(
                "Se o modelo ainda está carregando na GPU, tente de novo em alguns segundos."
                    .into(),
            ),
        }
    }

    pub(crate) fn no_models() -> Self {
        Self {
            kind: "empty".into(),
            message: "Nenhum modelo instalado no runtime local.".into(),
            hint: Some(format!(
                "Baixe um modelo, por exemplo: ollama pull {PREFERRED_VISION}"
            )),
        }
    }

    pub(crate) fn no_vision() -> Self {
        Self {
            kind: "empty".into(),
            message: "Nenhum modelo de visão instalado.".into(),
            hint: Some(format!(
                "Para analisar a tela: ollama pull {PREFERRED_VISION}"
            )),
        }
    }

    pub(crate) fn http(status: u16, body: &str) -> Self {
        let hint = (status == 404).then(|| {
            format!("Confira se o modelo existe: ollama list — sugestão {PREFERRED_VISION}")
        });
        Self {
            kind: "http".into(),
            message: format!("O runtime respondeu {status}: {}", trim_body(body)),
            hint,
        }
    }

    pub(crate) fn cancelled() -> Self {
        Self {
            kind: "cancelled".into(),
            message: "Cancelado.".into(),
            hint: None,
        }
    }

    pub(crate) fn other(message: impl Into<String>) -> Self {
        Self {
            kind: "other".into(),
            message: message.into(),
            hint: None,
        }
    }

    pub(crate) fn from_message(message: String) -> Self {
        Self::other(message)
    }
}

fn trim_body(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.len() > 280 {
        format!("{}…", &trimmed[..280])
    } else if trimmed.is_empty() {
        "sem detalhes".into()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum ApiErrorBody {
    Object { message: Option<String> },
    Text(String),
}

impl ApiErrorBody {
    pub(super) fn as_text(&self) -> String {
        match self {
            Self::Object { message } => message.clone().unwrap_or_else(|| "erro do runtime".into()),
            Self::Text(text) => text.clone(),
        }
    }
}
