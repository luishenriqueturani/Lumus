import { FormEvent, useEffect, useState } from "react";
import { useHotkey } from "../hooks/useHotkey";
import { useSettings } from "../hooks/useSettings";

type Props = {
  hotkey: ReturnType<typeof useHotkey>;
  settings: ReturnType<typeof useSettings>;
  onClose: () => void;
};

export function Settings({ hotkey, settings, onClose }: Props) {
  const prefs = settings.snapshot?.prefs;
  const [baseUrl, setBaseUrl] = useState(prefs?.llmBaseUrl ?? "http://127.0.0.1:11434");
  const [cloudUrl, setCloudUrl] = useState(prefs?.cloudBaseUrl ?? "");
  const [cloudKey, setCloudKey] = useState("");
  const [pullName, setPullName] = useState(settings.snapshot?.suggestedVision ?? "qwen2.5vl:7b");

  useEffect(() => {
    if (!prefs) {
      return;
    }
    setBaseUrl(prefs.llmBaseUrl);
    setCloudUrl(prefs.cloudBaseUrl);
  }, [prefs]);

  useEffect(() => {
    if (settings.snapshot?.suggestedVision) {
      setPullName(settings.snapshot.suggestedVision);
    }
  }, [settings.snapshot?.suggestedVision]);

  async function saveRuntime(event: FormEvent) {
    event.preventDefault();
    await settings.save({
      llmBaseUrl: baseUrl,
      cloudEnabled: prefs?.cloudEnabled ?? false,
      cloudBaseUrl: cloudUrl,
      cloudApiKey: cloudKey.trim() ? cloudKey : undefined,
    });
    setCloudKey("");
  }

  const suggested = settings.snapshot?.suggestedVision ?? "qwen2.5vl:7b";
  const suggestedEntry = settings.snapshot?.models.find((model) => model.id === suggested);
  const percent =
    settings.progress?.total && settings.progress.completed
      ? Math.round((settings.progress.completed / settings.progress.total) * 100)
      : null;

  return (
    <section className="settings">
      <header className="settings-head">
        <h1>Configurações</h1>
        <button type="button" className="linkish" onClick={onClose}>
          Voltar
        </button>
      </header>

      {settings.error ? (
        <p className="banner error" role="alert">
          {settings.error.message}
          {settings.error.hint ? <span className="hint-line">{settings.error.hint}</span> : null}
        </p>
      ) : null}

      <form className="settings-block" onSubmit={(event) => void saveRuntime(event)}>
        <h2>Runtime local</h2>
        <label htmlFor="llm-url">URL do Ollama</label>
        <input
          id="llm-url"
          value={baseUrl}
          onChange={(event) => setBaseUrl(event.target.value)}
          spellCheck={false}
        />
        <label className="check">
          <input
            type="checkbox"
            checked={prefs?.cloudEnabled ?? false}
            onChange={(event) => void settings.save({ cloudEnabled: event.target.checked })}
          />
          Usar API cloud no chat de texto
        </label>
        {prefs?.cloudEnabled ? (
          <>
            <p className="hint-line">Capturas de tela continuam no runtime local.</p>
            <label htmlFor="cloud-url">URL OpenAI-compatível</label>
            <input
              id="cloud-url"
              value={cloudUrl}
              onChange={(event) => setCloudUrl(event.target.value)}
              placeholder="https://api.openai.com/v1"
              spellCheck={false}
            />
            <label htmlFor="cloud-key">Chave da API</label>
            <input
              id="cloud-key"
              type="password"
              value={cloudKey}
              onChange={(event) => setCloudKey(event.target.value)}
              placeholder={prefs.cloudApiKeySet ? "Salva neste computador" : "sk-…"}
              autoComplete="off"
            />
          </>
        ) : null}
        <button type="submit" className="ghost">
          Salvar runtime
        </button>
      </form>

      <div className="settings-block">
        <h2>Notificações</h2>
        <label className="check">
          <input
            type="checkbox"
            checked={prefs?.notifications ?? true}
            onChange={(event) => void settings.save({ notifications: event.target.checked })}
          />
          Avisar quando a análise terminar com o overlay oculto
        </label>
      </div>

      <div className="settings-block">
        <h2>Atalhos</h2>
        <p>
          Overlay: <strong>{hotkey.status?.overlayLabel ?? "Ctrl+Alt+L"}</strong>
        </p>
        <div className="settings-row">
          <span>Captura</span>
          <button
            type="button"
            className={`hotkey-chip${hotkey.recording ? " recording" : ""}`}
            onClick={() => hotkey.setRecording((value) => !value)}
          >
            {hotkey.recording
              ? "Pressione o atalho… Esc cancela"
              : hotkey.status?.captureLabel ?? "Ctrl+Alt+S"}
          </button>
          {hotkey.status && hotkey.status.capture !== hotkey.status.captureDefault ? (
            <button type="button" className="linkish" onClick={() => hotkey.reset()}>
              Padrão
            </button>
          ) : null}
        </div>
      </div>

      <div className="settings-block">
        <h2>Modelos</h2>
        {suggestedEntry && !suggestedEntry.installed ? (
          <div className="banner">
            <p>
              Sugestão: {suggested}
              <span className="hint-line">Melhor opção de visão para estudar a tela.</span>
            </p>
            <button
              type="button"
              className="ghost"
              disabled={settings.busy}
              onClick={() => void settings.pull(suggested)}
            >
              Baixar {suggested}
            </button>
          </div>
        ) : null}

        {settings.pulling ? (
          <div className="progress" role="status">
            <span className="spinner" aria-hidden />
            <div>
              <p>Baixando {settings.pulling}…</p>
              <p className="hint-line">
                {percent != null ? `${percent}%` : settings.progress?.status ?? "preparando"}
              </p>
            </div>
            <button type="button" className="ghost" onClick={() => void settings.cancelPull()}>
              Cancelar
            </button>
          </div>
        ) : null}

        <ul className="model-list">
          {(settings.snapshot?.models ?? []).map((model) => (
            <li key={model.id}>
              <div>
                <strong>{model.id}</strong>
                <span className="hint-line">
                  {model.vision ? "visão" : "texto"}
                  {model.installed ? " · instalado" : " · não instalado"}
                  {model.activeVision ? " · ativo na tela" : ""}
                  {model.activeChat ? " · ativo no chat" : ""}
                </span>
              </div>
              <div className="model-actions">
                {!model.installed ? (
                  <button
                    type="button"
                    className="linkish"
                    disabled={settings.busy}
                    onClick={() => void settings.pull(model.id)}
                  >
                    Baixar
                  </button>
                ) : (
                  <>
                    {model.vision && !model.activeVision ? (
                      <button
                        type="button"
                        className="linkish"
                        disabled={settings.busy}
                        onClick={() => void settings.setModel(model.id, "vision")}
                      >
                        Usar na tela
                      </button>
                    ) : null}
                    {!model.activeChat ? (
                      <button
                        type="button"
                        className="linkish"
                        disabled={settings.busy}
                        onClick={() => void settings.setModel(model.id, "chat")}
                      >
                        Usar no chat
                      </button>
                    ) : null}
                    <button
                      type="button"
                      className="linkish"
                      disabled={settings.busy}
                      onClick={() => void settings.remove(model.id)}
                    >
                      Remover
                    </button>
                  </>
                )}
              </div>
            </li>
          ))}
        </ul>

        <form
          className="settings-row pull-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (pullName.trim()) {
              void settings.pull(pullName.trim());
            }
          }}
        >
          <input
            value={pullName}
            onChange={(event) => setPullName(event.target.value)}
            placeholder="ollama pull nome:tag"
            spellCheck={false}
            disabled={settings.busy}
          />
          <button type="submit" className="ghost" disabled={settings.busy || !pullName.trim()}>
            Baixar
          </button>
        </form>
      </div>
    </section>
  );
}
