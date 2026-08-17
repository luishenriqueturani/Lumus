import { invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useState } from "react";
import type { LlmError } from "./useLlm";

export type Capture = {
  mime: string;
  base64: string;
  source: string;
  bytes: number;
};

function asCaptureError(error: unknown): LlmError {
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
      return asCaptureError(JSON.parse(error));
    } catch {
      return { kind: "other", message: error };
    }
  }
  return { kind: "other", message: "Falha inesperada ao capturar a tela." };
}

export function useScreenshot() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<LlmError | null>(null);
  const [shot, setShot] = useState<Capture | null>(null);

  const capture = useCallback(async () => {
    if (!isTauri()) {
      setError({
        kind: "other",
        message: "Abra o Lumus pelo app Tauri para capturar a tela.",
      });
      return;
    }

    setBusy(true);
    setError(null);
    try {
      const next = await invoke<Capture>("capture_screen");
      setShot(next);
    } catch (caught) {
      setError(asCaptureError(caught));
    } finally {
      setBusy(false);
    }
  }, []);

  return { busy, error, shot, capture };
}
