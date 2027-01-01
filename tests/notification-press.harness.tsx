import { Loading, mount, resource, signal, Text, View } from "nsh";
import type { WindowRef } from "nsh/desktop";

import { dispatchNotificationPress, preloadCompletionSound } from "../src/desktop";
import { createNotificationPressHandlers, WorkbenchShell } from "../src/shell/workbench";
import { hydrateShellFromWorkspace, initWorkspaceStore, workspaceReady } from "../src/store";
import { BareButton } from "../src/ui";

/**
 * Headless test harness exercising real `WorkbenchShell`, SQLite persistence,
 * `Sound` preloading, and `dispatchNotificationPress` routing because
 * `nsh/test` `0.12.0` has no native `pressNotification` trigger and serializes
 * `modules` fake arguments across `JsonValue`.
 */
function NotificationPressHarness() {
  void preloadCompletionSound();
  const focusCount = signal(0);
  const lastDispatched = signal<string>("none");

  const fakeWindow = {
    focus: () => {
      focusCount.update((n) => n + 1);
    },
  } as unknown as WindowRef;

  const handlers = createNotificationPressHandlers(() => fakeWindow);

  const boot = resource(async () => {
    await initWorkspaceStore();
    hydrateShellFromWorkspace();
    return true;
  });

  const fire = (id: string, action: string | null) => {
    const matched = dispatchNotificationPress({ id, action }, handlers);
    lastDispatched.set(`${id}:${action ?? "body"}:${matched}`);
  };

  return (
    <Loading fallback={<View class="flex-1 bg-shell-bg" />}>
      <If when={boot() !== undefined && workspaceReady()}>
        <View class="flex-1 flex-col">
          <WorkbenchShell getWindow={() => fakeWindow} />
          <View class="flex-row items-center gap-2 bg-panel-bg px-2 py-1">
            <Text testID="notif-focus-count" class="text-xs text-fg-muted">
              {`focus:${focusCount()}`}
            </Text>
            <Text testID="notif-last" class="text-xs text-fg-muted">
              {lastDispatched()}
            </Text>
            <BareButton
              testID="notif-press-digest"
              accessibilityLabel="触发晨间概览通知"
              onPress={() => fire("kanon-digest-2026-11-20", null)}
            >
              <Text class="text-xs">digest</Text>
            </BareButton>
            <BareButton
              testID="notif-press-body"
              accessibilityLabel="触发任务通知正文"
              onPress={() => fire("kanon-due-1-2026-11-20", null)}
            >
              <Text class="text-xs">body</Text>
            </BareButton>
            <BareButton
              testID="notif-press-view"
              accessibilityLabel="触发查看任务动作"
              onPress={() => fire("kanon-due-1-2026-11-20", "view")}
            >
              <Text class="text-xs">view</Text>
            </BareButton>
            <BareButton
              testID="notif-press-complete"
              accessibilityLabel="触发标记完成动作"
              onPress={() => fire("kanon-due-1-2026-11-20", "complete")}
            >
              <Text class="text-xs">complete</Text>
            </BareButton>
            <BareButton
              testID="notif-press-view-trashed"
              accessibilityLabel="触发已删除查看任务动作"
              onPress={() => fire("kanon-due-2-2026-11-20", "view")}
            >
              <Text class="text-xs">view-trashed</Text>
            </BareButton>
            <BareButton
              testID="notif-press-complete-trashed"
              accessibilityLabel="触发已删除标记完成动作"
              onPress={() => fire("kanon-due-2-2026-11-20", "complete")}
            >
              <Text class="text-xs">complete-trashed</Text>
            </BareButton>
            <BareButton
              testID="notif-press-complete-missing"
              accessibilityLabel="触发不存在标记完成动作"
              onPress={() => fire("kanon-due-999999-2026-11-20", "complete")}
            >
              <Text class="text-xs">complete-missing</Text>
            </BareButton>
          </View>
        </View>
      </If>
    </Loading>
  );
}

mount(NotificationPressHarness);
