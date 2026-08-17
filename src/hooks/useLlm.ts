import { invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

export type LlmStatus = {
  online: boolean;
  baseUrl: string;
  models: string[];
};

export type ChatReply = {
  model: string;
  text: string;
};

export type LlmError = {
  kind: "offline" | "timeout" | "empty" | "http" | "other" | string;
  message: string;
  hint?: string | null;
};

function asLlmError(error: unknown): LlmError {
  if (error && typeof error === "object" && "message" in error && "kind" in error) {
    const payload = error as LlmError;
    return {
      kind: payload.kind,
      message: payload.message,
      hint: payload.hint,
    };
  }
  if (typeof error === "string") {
    try {
      return asLlmError(JSON.parse(error));
    } catch {
      return { kind: "other", message: error };
    }
  }
  return { kind: "other", message: "Falha inesperada ao falar com o runtime local." };
}

export function useLlm() {
  const [status, setStatus] = useState<LlmStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<LlmError | null>(null);
  const [reply, setReply] = useState<ChatReply | null>(null);

  const refreshStatus = useCallback(async () => {
    if (!isTauri()) {
      setStatus(null);
      setError({
        kind: "other",
        message: "Abra o Lumus pelo app Tauri para falar com o Ollama.",
      });
      return;
    }

    try {
      const next = await invoke<LlmStatus>("llm_status");
      setStatus(next);
      setError(null);
    } catch (caught) {
      setStatus({
        online: false,
        baseUrl: "http://127.0.0.1:11434",
        models: [],
      });
      setError(asLlmError(caught));
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
    const id = window.setInterval(() => void refreshStatus(), 10_000);
    return () => window.clearInterval(id);
  }, [refreshStatus]);

  const chat = useCallback(async (prompt: string) => {
    setBusy(true);
    setError(null);
    setReply(null);
    try {
      const next = await invoke<ChatReply>("llm_chat", { prompt });
      setReply(next);
    } catch (caught) {
      setError(asLlmError(caught));
    } finally {
      setBusy(false);
      void refreshStatus();
    }
  }, [refreshStatus]);

  return { status, busy, error, reply, chat, refreshStatus };
}
