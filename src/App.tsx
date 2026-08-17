import { FormEvent, KeyboardEvent, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Settings } from "./components/Settings";
import { useHotkey } from "./hooks/useHotkey";
import { useLlm } from "./hooks/useLlm";
import { useScreenshot } from "./hooks/useScreenshot";
import { useSettings } from "./hooks/useSettings";
import { STUDY_TEMPLATES } from "./prompts";
import "./App.css";

async function hideOverlay() {
  await getCurrentWindow().hide();
}

function App() {
  const [prompt, setPrompt] = useState("");
  const [copied, setCopied] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const { status, busy, error, reply, chat, cancel, reset, refreshStatus } = useLlm();
  const screenshot = useScreenshot();
  const hotkey = useHotkey();
  const settings = useSettings();
  const online = status?.online === true;
  const hasModels = (status?.models.length ?? 0) > 0;
  const needsVision = Boolean(screenshot.shot);
  const visionReady = status?.visionReady === true;
  const canAsk =
    online &&
    hasModels &&
    !busy &&
    !screenshot.busy &&
    (prompt.trim().length > 0 || Boolean(screenshot.shot)) &&
    (!needsVision || visionReady);
  const bannerError = error ?? screenshot.error ?? hotkey.error;

  async function ask(nextPrompt = prompt) {
    if (!online || !hasModels || busy || screenshot.busy) {
      return;
    }
    if (!nextPrompt.trim() && !screenshot.shot) {
      return;
    }
    await chat(nextPrompt, screenshot.shot);
  }

  async function copyResult() {
    if (!reply?.text) {
      return;
    }
    try {
      await navigator.clipboard.writeText(reply.text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    if (!canAsk) {
      return;
    }
    await ask();
  }

  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (canAsk) {
        void ask();
      }
    }
  }

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void listen("open-settings", () => {
      setShowSettings(true);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {
        // Fora do Tauri não há eventos de tray.
      });
    return () => unlisten?.();
  }, []);

  return (
    <div className="shell">
      <header className="titlebar" data-tauri-drag-region>
        <div className="title">
          <span className="brand">Lumus</span>
          <StatusPill status={status} />
        </div>
        <div className="titlebar-actions">
          <button
            type="button"
            className="icon-btn"
            onClick={() => {
              setShowSettings((open) => {
                const next = !open;
                if (next) {
                  void settings.refresh();
                } else {
                  void refreshStatus();
                }
                return next;
              });
            }}
            aria-label={showSettings ? "Voltar" : "Configurações"}
          >
            {showSettings ? "←" : "⚙"}
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={() => void hideOverlay()}
            aria-label="Ocultar janela"
          >
            ×
          </button>
        </div>
      </header>

      {showSettings ? (
        <Settings
          hotkey={hotkey}
          settings={settings}
          onClose={() => {
            setShowSettings(false);
            void refreshStatus();
            void settings.refresh();
          }}
        />
      ) : (
        <>
      <form className="prompt" onSubmit={(event) => void onSubmit(event)}>
        <label htmlFor="prompt">Pergunte ao Lumus</label>
        <textarea
          id="prompt"
          value={prompt}
          onChange={(event) => setPrompt(event.target.value)}
          onKeyDown={onKeyDown}
          placeholder={
            screenshot.shot
              ? "Pergunte sobre a captura, ou use um template…"
              : "Resuma, explique ou analise o que você está estudando…"
          }
          rows={4}
          autoFocus
          disabled={busy || screenshot.busy}
        />
        <div className="templates" role="group" aria-label="Templates de estudo">
          {STUDY_TEMPLATES.map((template) => (
            <button
              key={template.id}
              type="button"
              className={prompt === template.prompt ? "template active" : "template"}
              onClick={() => setPrompt(template.prompt)}
              disabled={busy || screenshot.busy}
            >
              {template.label}
            </button>
          ))}
        </div>
        <div className="actions">
          <button
            type="button"
            className="ghost"
            onClick={() => void screenshot.capture()}
            disabled={screenshot.busy || busy}
          >
            {screenshot.busy ? "Capturando…" : "Capturar tela"}
          </button>
          <button type="submit" disabled={!canAsk}>
            {busy ? "Pensando…" : screenshot.shot ? "Analisar tela" : "Perguntar"}
          </button>
        </div>
      </form>

      {status?.online && !hasModels && !bannerError ? (
        <p className="banner">
          Runtime online, mas sem modelos.
          <span className="hint-line">
            Sugestão: {status.preferredVision ?? "qwen2.5vl:7b"}. Abra as configurações para baixar.
          </span>
        </p>
      ) : null}

      {status?.online && hasModels && !status.visionReady && !bannerError ? (
        <p className="banner">
            Sem modelo de visão para analisar a tela.
          <span className="hint-line">
            Baixe {status.preferredVision ?? "qwen2.5vl:7b"} nas configurações.
          </span>
        </p>
      ) : null}

      {bannerError ? (
        <p className="banner error" role="alert">
          {bannerError.message}
          {bannerError.hint ? <span className="hint-line">{bannerError.hint}</span> : null}
        </p>
      ) : null}

      {screenshot.shot ? (
        <figure className="preview">
          <img
            src={`data:${screenshot.shot.mime};base64,${screenshot.shot.base64}`}
            alt="Captura de tela"
          />
          <figcaption>
            {screenshot.shot.source} · {Math.round(screenshot.shot.bytes / 1024)} KB
          </figcaption>
        </figure>
      ) : null}

      {busy ? (
        <div className="progress" role="status" aria-live="polite">
          <span className="spinner" aria-hidden />
          <div>
            <p>{screenshot.shot ? "Analisando a tela…" : "Gerando resposta…"}</p>
            <p className="hint-line">
              {reply?.text ? `${reply.text.length} caracteres` : "Aguardando o modelo"}
            </p>
          </div>
          <button type="button" className="ghost" onClick={() => void cancel()}>
            Cancelar
          </button>
        </div>
      ) : null}

      {reply && (reply.text || busy) ? (
        <section className="result">
          <div className="result-head">
            <p className="model">{reply.model}{busy ? " · streaming" : ""}</p>
            <div className="result-actions">
              <button
                type="button"
                className="linkish"
                onClick={() => void copyResult()}
                disabled={!reply.text}
              >
                {copied ? "Copiado" : "Copiar"}
              </button>
              <button
                type="button"
                className="linkish"
                onClick={() => {
                  setCopied(false);
                  reset();
                }}
                disabled={busy}
              >
                Nova análise
              </button>
            </div>
          </div>
          <p>{reply.text || "…"}</p>
        </section>
      ) : null}

      <footer className="hints">
        <span>Ctrl+Enter envia</span>
        <span>{hotkey.status?.overlayLabel ?? "Ctrl+Alt+L"} overlay</span>
        <span>Captura {hotkey.status?.captureLabel ?? "Ctrl+Alt+S"}</span>
      </footer>
        </>
      )}
    </div>
  );
}

function StatusPill({
  status,
}: {
  status: {
    online: boolean;
    models: string[];
    visionModel?: string | null;
    visionReady?: boolean;
    usingCloud?: boolean;
  } | null;
}) {
  if (!status) {
    return <span className="pill">Checando…</span>;
  }
  if (!status.online) {
    return (
      <span className="pill offline">
        <i /> Offline
      </span>
    );
  }
  if (status.models.length === 0) {
    return (
      <span className="pill online">
        <i />
        Online, sem modelos
      </span>
    );
  }
  return (
    <span className="pill online">
      <i />
      {status.usingCloud
        ? `Cloud${status.visionModel ? ` · ${status.visionModel}` : ""}`
        : status.visionModel
          ? `Online · ${status.visionModel}`
          : "Online, sem visão"}
    </span>
  );
}

export default App;
