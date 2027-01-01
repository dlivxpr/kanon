import { KanonRuntime } from "kanon-native";
import { Loading, mount, resource, View } from "nsh";
import { Window, type WindowRef } from "nsh/desktop";

import { WorkbenchShell } from "../src/shell/workbench";
import { hydrateShellFromWorkspace, initWorkspaceStore, workspaceReady } from "../src/store";

/** Isolated in-memory desktop harness for `EditorComposition.test.tsx`. */
function EditorCompositionHarness() {
  KanonRuntime.pinLocale();

  let mainWindow: WindowRef | null = null;
  const boot = resource(async () => {
    await initWorkspaceStore({ path: null, forceReopen: true });
    hydrateShellFromWorkspace();
    return true;
  });

  return (
    <Window
      id="main"
      title="Kanon"
      defaultSize={{ width: 1200, height: 800 }}
      minSize={{ width: 640, height: 480 }}
      titleBar={{ style: "hidden", height: 56 }}
      ref={(ref) => {
        mainWindow = ref;
      }}
    >
      <Loading fallback={<View class="flex-1 bg-shell-bg" />}>
        <If when={boot() && workspaceReady()} else={<View class="flex-1 bg-shell-bg" />}>
          <WorkbenchShell getWindow={() => mainWindow} />
        </If>
      </Loading>
    </Window>
  );
}

mount(EditorCompositionHarness);
