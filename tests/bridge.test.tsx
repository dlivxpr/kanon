import { KanonRuntime, KanonWorkspace } from "kanon-native";
import { expect, test } from "nsh/test";

import { floatingLocalTimeMs, openKanon } from "./support/workspace.ts";

test("bridge: direct KanonWorkspace enforces disposal and argument TypeErrors, and exposes documentTemplates", () => {
  const templates = KanonRuntime.documentTemplates();
  expect(templates.length).toBe(3);
  expect(templates[0].markdown.startsWith("## ")).toBe(true);

  const ws = KanonWorkspace.openInMemory("2026-11-20 10:15");
  expect(ws.id).toBeGreaterThan(0);
  expect(ws.clockSnapshot().now).toBe("2026-11-20 10:15");

  // Invalid numeric argument raises TypeError from the native bridge.
  expect(() => (ws.task as unknown as (id: string) => unknown)("not-a-number")).toThrow(TypeError);

  ws.dispose();
  expect(() => ws.workspaceStatus()).toThrow(TypeError);
});

test("bridge: revision, preferencesRevision, editorRevision, and clockNow propagate independently to JSX", async () => {
  const startTime = floatingLocalTimeMs("2026-11-20 10:15");
  const app = await openKanon("./bridge.probe.tsx", {
    platform: "macos",
    clockTime: startTime,
  });

  await app.press("id:btn-init");
  await app.waitUntil(() => app.texts("id:ready")[0] === "yes", { timeout: 3000 });
  expect(app.texts("id:live-rev")[0]).toBe("0");
  expect(app.texts("id:live-pref-rev")[0]).toBe("0");
  expect(app.texts("id:live-editor-rev")[0]).toBe("0");
  expect(app.texts("id:live-clock")[0]).toBe("2026-11-20 10:15");

  // Domain write bumps `revision` ONLY — NOT `preferencesRevision`.
  await app.press("id:btn-domain-write");
  await app.waitUntil(() => app.texts("id:live-rev")[0] === "1", { timeout: 3000 });
  expect(app.texts("id:live-pref-rev")[0]).toBe("0");

  // Preference write bumps `preferencesRevision` ONLY — NOT `revision`.
  await app.press("id:btn-pref-write");
  await app.waitUntil(() => app.texts("id:live-pref-rev")[0] === "1", { timeout: 3000 });
  expect(app.texts("id:live-rev")[0]).toBe("1");

  // Editor lock bumps `editorRevision`.
  await app.press("id:btn-editor-lock");
  await app.waitUntil(() => Number(app.texts("id:live-editor-rev")[0] ?? "0") > 0, {
    timeout: 3000,
  });

  // Advancing fixed clock updates `clockNow` reactively.
  await app.press("id:btn-advance-clock");
  await app.waitUntil(() => app.texts("id:live-clock")[0] === "2026-11-20 10:30", {
    timeout: 3000,
  });

  await app.press("id:btn-dispose");
});
