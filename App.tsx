import { ErrorBoundary, Loading, mount, platform, resource, Text, View } from "nsh";
import { Window, type WindowRef } from "nsh/desktop";
import { setLocale } from "nsh/i18n";

import { handleMainWindowClosePress, preloadCompletionSound } from "./src/desktop";
import { WorkbenchShell } from "./src/shell/workbench";
import {
  hydrateShellFromWorkspace,
  initWorkspaceStore,
  workspaceError,
  workspaceReady,
} from "./src/store";
import { Button, showAlertDialog } from "./src/ui";

function notifyQuitBlocked(reason: string): void {
  void showAlertDialog({
    title: "暂时无法退出",
    description: reason,
    actions: [{ id: "ok", label: "知道了", role: "default" }],
  });
}

/** Translates typed `KanonWorkspace.open` error prefixes into localized copy. */
function formatWorkspaceOpenError(raw: string): string {
  if (raw.includes("[ForeignDatabase]")) {
    return "此数据库属于其他应用。请选择 Kanon 工作区文件。";
  }
  if (raw.includes("[UnknownWorkspace]")) {
    return "无法识别此文件的工作区格式。请选择 Kanon 工作区文件。";
  }
  const newerMatch = /\[NewerWorkspace:(\d+)\]/.exec(raw);
  if (newerMatch) {
    return `此工作区需要更新版本的 Kanon（文件格式 ${newerMatch[1]}）。请更新 Kanon 后重试。`;
  }
  return `无法打开工作区：${raw}`;
}

function ErrorPanel(props: { message: string }) {
  return (
    <View
      testID="workspace-error-panel"
      class="flex-1 items-center justify-center bg-background p-8"
    >
      <Text role="status" class="text-sm text-destructive">
        {props.message}
      </Text>
    </View>
  );
}

function CrashFallback(props: { error: unknown; reset: () => void }) {
  return (
    <View
      testID="app-error-boundary"
      class="flex-1 items-center justify-center gap-3 bg-background p-8"
    >
      <Text role="status" class="text-base font-semibold text-fg-primary">
        界面发生意外错误
      </Text>
      <Text class="text-sm text-fg-muted">{String(props.error)}</Text>
      <Button variant="primary" size="sm" label="重试" onPress={props.reset} />
    </View>
  );
}

/** Live TSX root component for Kanon's hybrid desktop workbench. */
export function App() {
  // Pin zh-CN locale so Han glyph shaping stays Simplified Chinese regardless of OS locale.
  setLocale("zh-CN");
  // Preload completion tone once at startup so Task completion playback is immediate.
  void preloadCompletionSound();

  let mainWindow: WindowRef | null = null;

  // Use `resource` instead of a bare IIFE so `<Loading>` coordinates initial mount;
  // do NOT dispose the module-level `KanonWorkspace` in `cleanup` so TSX hot updates
  // of `App.tsx` preserve SQLite state and open tabs.
  const boot = resource(async () => {
    try {
      await initWorkspaceStore();
      hydrateShellFromWorkspace();
      return true;
    } catch {
      // Error text is captured in `workspaceError()` for the localized error panel.
      return false;
    }
  });

  return (
    <Window
      id="main"
      title="Kanon"
      closeOnPress={false}
      defaultSize={{ width: 1200, height: 800 }}
      minSize={{ width: 640, height: 480 }}
      smoothWheel={true}
      titleBar={
        platform.os === "macos"
          ? { style: "hidden", height: 56, controlsOffset: { x: 21, y: 21 } }
          : { style: "hidden", height: 56 }
      }
      ref={(ref) => {
        mainWindow = ref;
      }}
      onClosePress={(e) =>
        handleMainWindowClosePress(e.reason, mainWindow, undefined, notifyQuitBlocked)
      }
    >
      <ErrorBoundary fallback={(err, reset) => <CrashFallback error={err} reset={reset} />}>
        <Loading fallback={<View class="flex-1 bg-shell-bg" />}>
          <If
            when={workspaceError()}
            else={
              <If
                when={boot() !== undefined && workspaceReady()}
                else={<View class="flex-1 bg-shell-bg" />}
              >
                <WorkbenchShell getWindow={() => mainWindow} />
              </If>
            }
          >
            {(err) => <ErrorPanel message={formatWorkspaceOpenError(err())} />}
          </If>
        </Loading>
      </ErrorBoundary>
    </Window>
  );
}

mount(App);
