import { cleanup, platform } from "nsh";
import { Application, isAvailable, Tray, type WindowRef } from "nsh/desktop";

import { workspaceInstance } from "../store/workspace";

const TRAY_SVG =
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">` +
  `<rect x="3" y="3" width="18" height="18" rx="4" stroke-width="1.75"/>` +
  `<path d="M8 7.5v9m0-3 7-6m-4.5 3.8 3.1 4.6 3.5-3.8" stroke-width="2"/>` +
  `</svg>`;

const TRAY_ICON_URI = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(TRAY_SVG)}`;

export interface QuitFlushOutcome {
  ok: boolean;
  reason?: string | null;
}

/**
 * Flushes all dirty Document editors on the active workspace before quitting.
 * Returns `{ ok: false, reason }` if any editor has an active IME composition,
 * unresolved conflict, or failed SQLite write.
 */
export function evaluateQuitFlush(): QuitFlushOutcome {
  const ws = workspaceInstance();
  if (!ws) {
    return { ok: true };
  }
  const result = ws.flushAllEditors();
  if (result.allSaved) {
    return { ok: true };
  }
  return { ok: false, reason: result.reason };
}

export interface DesktopLifecycleOptions {
  /** Returns the current main `WindowRef`, if mounted. */
  getWindow: () => WindowRef | null;
  /** Optional custom flush guard override (primarily for tests). */
  flushBeforeQuit?: () => QuitFlushOutcome;
  /** Optional notice callback when quit is cancelled due to IME or save failure. */
  onQuitBlocked?: (reason: string) => void;
}

/**
 * Installs desktop close-to-tray, system tray menu, reopen restore, and
 * quit-guard editor flush coordination for macOS and Windows.
 */
export function installDesktopLifecycle(options: DesktopLifecycleOptions): () => void {
  const desktopHost = isAvailable && (platform.os === "macos" || platform.os === "windows");
  const flush = options.flushBeforeQuit ?? evaluateQuitFlush;

  const restoreWindow = () => {
    options.getWindow()?.focus();
  };

  const handleQuitRequest = () => {
    const result = flush();
    if (result.ok) {
      Application.quit();
      return;
    }
    Application.cancelQuitRequest();
    restoreWindow();
    if (result.reason) {
      options.onQuitBlocked?.(result.reason);
    }
  };

  if (desktopHost) {
    Application.setQuitMode("explicit");
    Application.setQuitRequestOptions({ system: true });
  }

  const stopQuit = Application.on("quitRequest", handleQuitRequest);
  const stopReopen = Application.on("reopen", restoreWindow);

  if (desktopHost) {
    Tray.set({
      icon: TRAY_ICON_URI,
      tooltip: "Kanon",
      onClick: restoreWindow,
      menu: [
        { label: "显示 Kanon", onSelect: restoreWindow },
        { type: "separator" },
        { label: "退出 Kanon", onSelect: handleQuitRequest },
      ],
    });
  }

  const dispose = () => {
    stopQuit();
    stopReopen();
    if (desktopHost) {
      Tray.set(null);
    }
  };

  cleanup(dispose);
  return dispose;
}

/**
 * Handles `<Window onClosePress>` for Kanon's main window:
 * system shutdown/logout triggers the quit guard; user close hides to tray.
 */
export function handleMainWindowClosePress(
  reason: "closeButton" | "shortcut" | "menu" | "taskbar" | "system",
  windowRef: WindowRef | null,
  flushBeforeQuit: () => QuitFlushOutcome = evaluateQuitFlush,
  onQuitBlocked?: (reason: string) => void,
): void {
  if (reason === "system") {
    const result = flushBeforeQuit();
    if (result.ok) {
      Application.quit();
    } else {
      Application.cancelQuitRequest();
      windowRef?.focus();
      if (result.reason) {
        onQuitBlocked?.(result.reason);
      }
    }
    return;
  }
  windowRef?.hide();
}
