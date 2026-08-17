import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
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

  useEffect(() => {
    if (!isTauri()) {
      return;
    }

    let cancelled = false;
    const acc: Array<() => void> = [];

    const keep = (unlisten: () => void) => {
      if (cancelled) {
        unlisten();
      } else {
        acc.push(unlisten);
      }
    };

    void listen("screenshot-started", () => {
      setBusy(true);
      setError(null);
    }).then(keep);

    void listen<Capture>("screenshot-captured", (event) => {
      setShot(event.payload);
      setBusy(false);
      setError(null);
    }).then(keep);

    void listen<LlmError>("screenshot-error", (event) => {
      setError(asCaptureError(event.payload));
      setBusy(false);
    }).then(keep);

    return () => {
      cancelled = true;
      acc.forEach((unlisten) => unlisten());
    };
  }, []);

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
