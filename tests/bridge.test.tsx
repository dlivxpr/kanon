import { KanonRuntime, KanonWorkspace } from "kanon-native";
import { expect, test } from "nsh/test";

import { createIsolatedWorkspace, floatingLocalTimeMs, openKanon } from "./support/workspace.ts";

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

test("bridge: completion tone is preloaded once at startup and played only on completion when enabled", async () => {
  const ctx = createIsolatedWorkspace("kanon-completion-sound");
  let taskId = 0;
  ctx.seed((ws) => {
    const created = ws.createTask({
      title: "音效验证任务",
      scheduledDate: "2026-11-20",
    });
    taskId = created.task.id;
  }, "2026-11-20 10:15");

  const startTime = floatingLocalTimeMs("2026-11-20 10:15");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: startTime,
  });
  await app.waitFor("text:音效验证任务");

  await app.waitUntil(() => app.audio().some((call) => call.command === "load"), {
    timeout: 3000,
  });
  const loadsAtBoot = app.audio().filter((call) => call.command === "load");
  expect(loadsAtBoot.length).toBe(1);
  expect(loadsAtBoot[0].src.endsWith(".wav")).toBe(true);
  expect(app.audio().filter((call) => call.command === "play").length).toBe(0);

  // Completing the task plays the preloaded sound immediately without reloading.
  await app.press("label:完成 音效验证任务 >> nth=0");
  await app.waitUntil(() => app.audio().filter((call) => call.command === "play").length === 1, {
    timeout: 3000,
  });
  expect(app.audio().filter((call) => call.command === "load").length).toBe(1);
  expect(app.audio().filter((call) => call.command === "play")[0].src).toBe(loadsAtBoot[0].src);

  // Unchecking done -> todo must not replay the completion tone.
  await app.press("label:完成 音效验证任务 >> nth=0");
  await app.wait(50);
  expect(app.audio().filter((call) => call.command === "play").length).toBe(1);

  // Disabling completion_sound via Settings suppresses playback on completion.
  await app.press("id:nav-设置");
  await app.waitFor("role:header[设置]");
  await app.press("label:任务完成音效");
  await app.press("id:nav-今天");
  await app.waitFor("text:音效验证任务");
  await app.press("label:完成 音效验证任务 >> nth=0");
  await app.waitUntil(
    () => ctx.inspect((ws) => ws.task(taskId)?.task.status === "done", "2026-11-20 10:15"),
    { timeout: 3000 },
  );
  expect(app.audio().filter((call) => call.command === "play").length).toBe(1);
});

test("bridge: Task completion succeeds silently when Sound.load is unavailable", async () => {
  const ctx = createIsolatedWorkspace("kanon-sound-unavailable");
  let taskId = 0;
  let loadAttempts = 0;
  ctx.seed((ws) => {
    const created = ws.createTask({
      title: "静音回退任务",
      scheduledDate: "2026-11-20",
    });
    taskId = created.task.id;
  }, "2026-11-20 10:15");

  const startTime = floatingLocalTimeMs("2026-11-20 10:15");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: startTime,
    modules: {
      nsh: {
        "Sound.load": () => {
          loadAttempts += 1;
          throw new Error("ERR_FEATURE_UNAVAILABLE_ON_PLATFORM");
        },
      },
    },
  });
  await app.waitFor("text:静音回退任务");
  await app.press("label:完成 静音回退任务 >> nth=0");
  await app.waitUntil(
    () => ctx.inspect((ws) => ws.task(taskId)?.task.status === "done", "2026-11-20 10:15"),
    { timeout: 3000 },
  );
  expect(loadAttempts).toBe(1);
});
