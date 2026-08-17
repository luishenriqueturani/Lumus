import { invoke, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { LlmError } from "./useLlm";

export type HotkeyStatus = {
  overlay: string;
  overlayLabel: string;
  capture: string;
  captureLabel: string;
  captureDefault: string;
  captureRegistered: boolean;
  captureError: string | null;
};

function asHotkeyError(error: unknown): LlmError {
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
      return asHotkeyError(JSON.parse(error));
    } catch {
      return { kind: "other", message: error };
    }
  }
  return { kind: "other", message: "Não foi possível atualizar o atalho." };
}

function tokenFromCode(code: string): string | null {
  if (code.startsWith("Key") && code.length === 4) {
    return code.slice(3).toLowerCase();
  }
  if (code.startsWith("Digit") && code.length === 6) {
    return code.slice(5);
  }
  if (/^F\d{1,2}$/.test(code)) {
    return code.toLowerCase();
  }
  const mapped: Record<string, string> = {
    PrintScreen: "printscreen",
    Space: "space",
    Minus: "-",
    Equal: "=",
    BracketLeft: "[",
    BracketRight: "]",
    Backslash: "\\",
    Semicolon: ";",
    Quote: "'",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Backquote: "`",
    ArrowUp: "up",
    ArrowDown: "down",
    ArrowLeft: "left",
    ArrowRight: "right",
    Home: "home",
    End: "end",
    PageUp: "pageup",
    PageDown: "pagedown",
    Insert: "insert",
    Delete: "delete",
  };
  return mapped[code] ?? null;
}

export function shortcutFromEvent(event: KeyboardEvent): string | null {
  if (event.key === "Escape" || event.key === "Tab") {
    return null;
  }
  if (event.key === "Control" || event.key === "Alt" || event.key === "Shift" || event.key === "Meta") {
    return null;
  }

  const token = tokenFromCode(event.code);
  if (!token) {
    return null;
  }

  const parts: string[] = [];
  if (event.ctrlKey) {
    parts.push("ctrl");
  }
  if (event.altKey) {
    parts.push("alt");
  }
  if (event.metaKey) {
    parts.push("super");
  }
  if (event.shiftKey) {
    parts.push("shift");
  }
  if (parts.length === 0 && token !== "printscreen") {
    return null;
  }
  parts.push(token);
  return parts.join("+");
}

export function useHotkey() {
  const [status, setStatus] = useState<HotkeyStatus | null>(null);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<LlmError | null>(null);

  const refresh = useCallback(async () => {
    if (!isTauri()) {
      return;
    }
    try {
      const next = await invoke<HotkeyStatus>("hotkey_status");
      setStatus(next);
      if (next.captureError && !next.captureRegistered) {
        setError({
          kind: "conflict",
          message: `Atalho de captura ${next.captureLabel} não está ativo.`,
          hint: next.captureError,
        });
      } else {
        setError(null);
      }
    } catch (caught) {
      setError(asHotkeyError(caught));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const apply = useCallback(
    async (shortcut: string) => {
      if (!isTauri()) {
        setError({
          kind: "other",
          message: "Abra o Lumus pelo app Tauri para alterar o atalho.",
        });
        return;
      }
      setError(null);
      try {
        const next = await invoke<HotkeyStatus>("set_capture_hotkey", { shortcut });
        setStatus(next);
        setRecording(false);
      } catch (caught) {
        setError(asHotkeyError(caught));
        setRecording(false);
        void refresh();
      }
    },
    [refresh],
  );

  useEffect(() => {
    if (!recording) {
      return;
    }

    function onKeyDown(event: KeyboardEvent) {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setRecording(false);
        return;
      }
      const shortcut = shortcutFromEvent(event);
      if (shortcut) {
        void apply(shortcut);
      }
    }

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recording, apply]);

  const reset = useCallback(() => {
    void apply("");
  }, [apply]);

  return { status, recording, error, setRecording, reset };
}
