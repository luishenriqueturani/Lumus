import { FormEvent, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./App.css";

async function hideOverlay() {
  await getCurrentWindow().hide();
}

function App() {
  const [prompt, setPrompt] = useState("");
  const [notice, setNotice] = useState<string | null>(null);

  function onSubmit(event: FormEvent) {
    event.preventDefault();
    const text = prompt.trim();
    if (!text) {
      return;
    }
    setNotice(
      "A conexão com a IA local entra na próxima fase. Por enquanto o overlay, a bandeja e os atalhos já funcionam.",
    );
  }

  return (
    <div className="shell">
      <header className="titlebar" data-tauri-drag-region>
        <span className="brand">Lumus</span>
        <button
          type="button"
          className="icon-btn"
          onClick={() => void hideOverlay()}
          aria-label="Ocultar janela"
        >
          ×
        </button>
      </header>

      <form className="prompt" onSubmit={onSubmit}>
        <label htmlFor="prompt">Pergunte ao Lumus</label>
        <textarea
          id="prompt"
          value={prompt}
          onChange={(event) => setPrompt(event.target.value)}
          placeholder="Resuma, explique ou analise o que você está estudando…"
          rows={4}
          autoFocus
        />
        <div className="actions">
          <button type="submit">Perguntar</button>
        </div>
      </form>

      {notice ? <p className="notice">{notice}</p> : null}

      <footer className="hints">
        <span>Ctrl+Alt+L</span>
        <span>Tecla Copilot</span>
        <span>Bandeja do sistema</span>
      </footer>
    </div>
  );
}

export default App;
