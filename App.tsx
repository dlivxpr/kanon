import { KanonRuntime } from "kanon-native";
import { cleanup, mount, Text, View } from "nsh";
import { Window, type WindowRef } from "nsh/desktop";

import { handleMainWindowClosePress } from "./src/desktop";
import { WorkbenchShell } from "./src/shell/workbench";
import {
  disposeWorkspaceStore,
  hydrateShellFromWorkspace,
  initWorkspaceStore,
  workspaceError,
  workspaceReady,
} from "./src/store";
import { showAlertDialog } from "./src/ui";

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

/** Live TSX root component for Kanon's hybrid desktop workbench. */
export function App() {
  // Pin zh-CN locale so Han glyph shaping stays Simplified Chinese regardless of OS locale.
  KanonRuntime.pinLocale();

  let mainWindow: WindowRef | null = null;

  void (async () => {
    try {
      await initWorkspaceStore();
      hydrateShellFromWorkspace();
    } catch {
      // Error text is captured in `workspaceError()` for the localized error panel.
    }
  })();

  cleanup(() => {
    disposeWorkspaceStore();
  });

  return (
    <Window
      id="main"
      title="Kanon"
      closeOnPress={false}
      defaultSize={{ width: 1200, height: 800 }}
      minSize={{ width: 640, height: 480 }}
      titleBar={{ style: "hidden", height: 56 }}
      ref={(ref) => {
        mainWindow = ref;
      }}
      onClosePress={(e) =>
        handleMainWindowClosePress(e.reason, mainWindow, undefined, notifyQuitBlocked)
      }
    >
      <If
        when={workspaceError()}
        else={
          <If
            when={workspaceReady()}
            else={<View class="flex-1 bg-shell-bg" />}
          >
            <WorkbenchShell getWindow={() => mainWindow} />
          </If>
        }
      >
        {(err) => <ErrorPanel message={formatWorkspaceOpenError(err())} />}
      </If>
    </Window>
  );
}

mount(App);
