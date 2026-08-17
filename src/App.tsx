import { FormEvent, KeyboardEvent, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useHotkey } from "./hooks/useHotkey";
import { useLlm } from "./hooks/useLlm";
import { useScreenshot } from "./hooks/useScreenshot";
import "./App.css";

async function hideOverlay() {
  await getCurrentWindow().hide();
}

function App() {
  const [prompt, setPrompt] = useState("");
  const { status, busy, error, reply, chat } = useLlm();
  const screenshot = useScreenshot();
  const hotkey = useHotkey();
  const online = status?.online === true;
  const hasModels = (status?.models.length ?? 0) > 0;
  const canAsk = online && hasModels && !busy && !screenshot.busy && prompt.trim().length > 0;
  const bannerError = error ?? screenshot.error ?? hotkey.error;

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    if (!canAsk) {
      return;
    }
    await chat(prompt);
  }

  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (canAsk) {
        void chat(prompt);
      }
    }
  }

  return (
    <div className="shell">
      <header className="titlebar" data-tauri-drag-region>
        <div className="title">
          <span className="brand">Lumus</span>
          <StatusPill status={status} />
        </div>
        <button
          type="button"
          className="icon-btn"
          onClick={() => void hideOverlay()}
          aria-label="Ocultar janela"
        >
          ×
        </button>
      </header>

      <form className="prompt" onSubmit={(event) => void onSubmit(event)}>
        <label htmlFor="prompt">Pergunte ao Lumus</label>
        <textarea
          id="prompt"
          value={prompt}
          onChange={(event) => setPrompt(event.target.value)}
          onKeyDown={onKeyDown}
          placeholder="Resuma, explique ou analise o que você está estudando…"
          rows={4}
          autoFocus
          disabled={busy || screenshot.busy}
        />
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
            {busy ? "Pensando…" : "Perguntar"}
          </button>
        </div>
      </form>

      {status?.online && !hasModels && !bannerError ? (
        <p className="banner">
          Runtime online, mas sem modelos.
          <span className="hint-line">
            Sugestão: qwen2.5vl:7b. Por enquanto: ollama pull qwen2.5vl:7b — o download pela UI entra nas configurações.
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

      {reply ? (
        <section className="result">
          <p className="model">{reply.model}</p>
          <p>{reply.text}</p>
        </section>
      ) : null}

      <footer className="hints">
        <span>Ctrl+Enter envia</span>
        <span>{hotkey.status?.overlayLabel ?? "Ctrl+Alt+L"} overlay</span>
        <button
          type="button"
          className={`hotkey-chip${hotkey.recording ? " recording" : ""}`}
          onClick={() => hotkey.setRecording((value) => !value)}
        >
          {hotkey.recording
            ? "Pressione o atalho… Esc cancela"
            : `Captura ${hotkey.status?.captureLabel ?? "Ctrl+Alt+S"}`}
        </button>
        {hotkey.status && hotkey.status.capture !== hotkey.status.captureDefault ? (
          <button type="button" className="linkish" onClick={() => hotkey.reset()}>
            Padrão
          </button>
        ) : null}
      </footer>
    </div>
  );
}

function StatusPill({
  status,
}: {
  status: { online: boolean; models: string[] } | null;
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
  const count = status.models.length;
  return (
    <span className="pill online">
      <i />
      {count === 0
        ? "Online, sem modelos"
        : `Online · ${count} modelo${count === 1 ? "" : "s"}`}
    </span>
  );
}

export default App;
