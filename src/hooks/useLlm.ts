import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  isPermissionGranted,
  requestPermission,
} from "@tauri-apps/plugin-notification";

export type LlmStatus = {
  online: boolean;
  baseUrl: string;
  models: string[];
  visionModel?: string | null;
  visionReady?: boolean;
  visionModels?: string[];
  preferredVision?: string;
  usingCloud?: boolean;
  notifications?: boolean;
  chatModel?: string | null;
};

export type ChatReply = {
  model: string;
  text: string;
};

export type ChatImage = {
  mime: string;
  base64: string;
};

export type LlmError = {
  kind: "offline" | "timeout" | "empty" | "http" | "other" | "cancelled" | string;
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

async function ensureNotifyPermission() {
  if (!isTauri()) {
    return;
  }
  try {
    const granted = await isPermissionGranted();
    if (!granted) {
      await requestPermission();
    }
  } catch {
    // Portal de notificação pode não estar disponível.
  }
}

export function useLlm() {
  const [status, setStatus] = useState<LlmStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<LlmError | null>(null);
  const [reply, setReply] = useState<ChatReply | null>(null);
  const busyRef = useRef(false);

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
    } catch (caught) {
      setStatus({
        online: false,
        baseUrl: "http://127.0.0.1:11434",
        models: [],
        visionReady: false,
      });
      setError(asLlmError(caught));
    }
  }, []);

  useEffect(() => {
    void ensureNotifyPermission();
    void refreshStatus();
    const id = window.setInterval(() => void refreshStatus(), 10_000);
    return () => window.clearInterval(id);
  }, [refreshStatus]);

  const chat = useCallback(
    async (prompt: string, image?: ChatImage | null) => {
      busyRef.current = true;
      setBusy(true);
      setError(null);
      setReply({ model: status?.visionModel || status?.models[0] || "…", text: "" });
      try {
        const onChunk = new Channel<string>();
        onChunk.onmessage = (chunk) => {
          setReply((current) =>
            current
              ? { ...current, text: current.text + chunk }
              : { model: "…", text: chunk },
          );
        };
        const next = await invoke<ChatReply>("llm_chat", {
          prompt,
          image: image ?? null,
          onChunk,
        });
        setReply(next);
      } catch (caught) {
        const next = asLlmError(caught);
        if (next.kind !== "cancelled") {
          setError(next);
        }
      } finally {
        busyRef.current = false;
        setBusy(false);
        void refreshStatus();
      }
    },
    [refreshStatus, status?.models, status?.visionModel],
  );

  const cancel = useCallback(async () => {
    if (!isTauri()) {
      return;
    }
    await invoke("llm_cancel");
  }, []);

  const reset = useCallback(() => {
    setReply(null);
    setError(null);
  }, []);

  return { status, busy, error, reply, chat, cancel, reset, refreshStatus };
}
