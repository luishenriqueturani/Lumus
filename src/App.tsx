import { FormEvent, KeyboardEvent, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useLlm } from "./hooks/useLlm";
import "./App.css";

async function hideOverlay() {
  await getCurrentWindow().hide();
}

function App() {
  const [prompt, setPrompt] = useState("");
  const { status, busy, error, reply, chat } = useLlm();
  const online = status?.online === true;
  const hasModels = (status?.models.length ?? 0) > 0;
  const canAsk = online && hasModels && !busy && prompt.trim().length > 0;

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
          disabled={busy}
        />
        <div className="actions">
          <button type="submit" disabled={!canAsk}>
            {busy ? "Pensando…" : "Perguntar"}
          </button>
        </div>
      </form>

      {status?.online && !hasModels && !error ? (
        <p className="banner">
          Runtime online, mas sem modelos.
          <span className="hint-line">
            Sugestão: qwen2.5vl:7b. Por enquanto: ollama pull qwen2.5vl:7b — o download pela UI entra nas configurações.
          </span>
        </p>
      ) : null}

      {error ? (
        <p className="banner error" role="alert">
          {error.message}
          {error.hint ? <span className="hint-line">{error.hint}</span> : null}
        </p>
      ) : null}

      {reply ? (
        <section className="result">
          <p className="model">{reply.model}</p>
          <p>{reply.text}</p>
        </section>
      ) : null}

      <footer className="hints">
        <span>Ctrl+Enter envia</span>
        <span>Ctrl+Alt+L</span>
        <span>Bandeja do sistema</span>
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
