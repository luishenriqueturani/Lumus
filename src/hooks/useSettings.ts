import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { LlmError } from "./useLlm";

export type PrefsView = {
  llmBaseUrl: string;
  visionModel: string | null;
  chatModel: string | null;
  notifications: boolean;
  cloudEnabled: boolean;
  cloudBaseUrl: string;
  cloudApiKeySet: boolean;
};

export type ModelEntry = {
  id: string;
  family: string | null;
  vision: boolean;
  installed: boolean;
  preferred: boolean;
  activeVision: boolean;
  activeChat: boolean;
};

export type SettingsSnapshot = {
  prefs: PrefsView;
  models: ModelEntry[];
  suggestedVision: string;
};

export type PrefsPatch = {
  llmBaseUrl?: string;
  visionModel?: string;
  chatModel?: string;
  notifications?: boolean;
  cloudEnabled?: boolean;
  cloudBaseUrl?: string;
  cloudApiKey?: string;
};

export type PullProgress = {
  status: string;
  completed?: number | null;
  total?: number | null;
  done: boolean;
};

function asError(error: unknown): LlmError {
  if (error && typeof error === "object" && "message" in error) {
    const payload = error as LlmError;
    return {
      kind: payload.kind ?? "other",
      message: payload.message,
      hint: payload.hint,
    };
  }
  if (typeof error === "string") {
    try {
      return asError(JSON.parse(error));
    } catch {
      return { kind: "other", message: error };
    }
  }
  return { kind: "other", message: "Não foi possível atualizar as configurações." };
}

export function useSettings() {
  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [error, setError] = useState<LlmError | null>(null);
  const [busy, setBusy] = useState(false);
  const [pulling, setPulling] = useState<string | null>(null);
  const [progress, setProgress] = useState<PullProgress | null>(null);

  const refresh = useCallback(async () => {
    if (!isTauri()) {
      return;
    }
    try {
      const next = await invoke<SettingsSnapshot>("settings_get");
      setSnapshot(next);
    } catch (caught) {
      setError(asError(caught));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const save = useCallback(async (patch: PrefsPatch) => {
    if (!isTauri()) {
      return;
    }
    setError(null);
    try {
      const next = await invoke<SettingsSnapshot>("settings_set", { patch });
      setSnapshot(next);
    } catch (caught) {
      setError(asError(caught));
    }
  }, []);

  const setModel = useCallback(async (id: string, role: "vision" | "chat") => {
    if (!isTauri()) {
      return;
    }
    setError(null);
    try {
      const next = await invoke<SettingsSnapshot>("llm_set_model", { id, role });
      setSnapshot(next);
    } catch (caught) {
      setError(asError(caught));
    }
  }, []);

  const pull = useCallback(async (name: string) => {
    if (!isTauri()) {
      return;
    }
    setError(null);
    setBusy(true);
    setPulling(name);
    setProgress({ status: "preparando", done: false });
    try {
      const onProgress = new Channel<PullProgress>();
      onProgress.onmessage = (chunk) => {
        setProgress(chunk);
      };
      const next = await invoke<SettingsSnapshot>("llm_pull", { name, onProgress });
      setSnapshot(next);
    } catch (caught) {
      const next = asError(caught);
      if (next.kind !== "cancelled") {
        setError(next);
      }
    } finally {
      setBusy(false);
      setPulling(null);
      setProgress(null);
    }
  }, []);

  const cancelPull = useCallback(async () => {
    if (!isTauri()) {
      return;
    }
    await invoke("llm_cancel_pull");
  }, []);

  const remove = useCallback(async (name: string) => {
    if (!isTauri()) {
      return;
    }
    setError(null);
    setBusy(true);
    try {
      const next = await invoke<SettingsSnapshot>("llm_delete", { name });
      setSnapshot(next);
    } catch (caught) {
      setError(asError(caught));
    } finally {
      setBusy(false);
    }
  }, []);

  return {
    snapshot,
    error,
    busy,
    pulling,
    progress,
    refresh,
    save,
    setModel,
    pull,
    cancelPull,
    remove,
  };
}
