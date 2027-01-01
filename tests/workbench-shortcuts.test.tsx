import { expect, test } from "nsh/test";

import { openKanon } from "./support/workspace.ts";

test("workbench global shortcuts control palette, tabs, sidebar, panel, and settings", async () => {
  const app = await openKanon("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("id:window-topbar");

  // Mod+K opens global search, Escape closes.
  await app.keyboard.press("cmd+k");
  await app.waitFor("role:dialog[全局搜索]");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[全局搜索]", { state: "gone" });

  // Mod+T opens a new Start tab, Mod+1 returns to Today, Mod+Tab cycles forward.
  await app.keyboard.press("cmd+t");
  await app.waitFor("id:start-heading");
  await app.keyboard.press("cmd+1");
  await app.waitFor("id:date-strip");
  await app.keyboard.press("cmd+tab");
  await app.waitFor("id:start-heading");

  // Mod+W closes active tab, Mod+Shift+T reopens it.
  await app.keyboard.press("cmd+w");
  await app.waitFor("id:date-strip");
  await app.keyboard.press("cmd+shift+t");
  await app.waitFor("id:start-heading");

  // Mod+. toggles right context panel.
  expect(app.shows("id:context-pane")).toBe(true);
  await app.keyboard.press("cmd+.");
  await app.waitFor("id:context-pane", { state: "gone" });
  await app.keyboard.press("cmd+.");
  await app.waitFor("id:context-pane");

  // Mod+\ toggles sidebar collapse/expand.
  const expandedSidebar = app.layout("id:nav-今天")!;
  await app.keyboard.press("cmd+\\");
  await app.waitUntil(
    () => (app.layout("id:nav-今天")?.width ?? expandedSidebar.width) < expandedSidebar.width,
    { timeout: 2000 },
  );
  await app.keyboard.press("cmd+\\");
  await app.waitUntil(() => (app.layout("id:nav-今天")?.width ?? 0) >= expandedSidebar.width, {
    timeout: 2000,
  });

  // Mod+, opens Settings.
  await app.keyboard.press("cmd+,");
  await app.waitFor("label:标签页 设置");
});

test("document-scoped shortcuts mod+e, mod+f, and cmd+alt+f control read/edit and find/replace", async () => {
  const app = await openKanon("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("id:window-topbar");

  // Create a Knowledge Base and Document so DocumentCanvas mounts.
  await app.press("label:快速新建");
  await app.waitFor("role:dialog[快速新建]");
  await app.press("role:dialog[快速新建] >> label:新建知识库");
  await app.type("label:名称", "快捷键手册");
  await app.press("role:dialog[新建知识库] >> role:button[创建]");
  await app.waitFor("label:标签页 快捷键手册");

  await app.press("label:快速新建");
  await app.waitFor("role:dialog[快速新建]");
  await app.press("role:dialog[快速新建] >> label:新建文档");
  await app.type("label:名称", "测试快捷键文档");
  await app.press("role:dialog[新建文档] >> role:button[创建]");
  await app.waitFor("label:完成");

  // Mod+E toggles edit -> read -> edit.
  await app.keyboard.press("cmd+e");
  await app.waitFor("label:编辑");
  await app.keyboard.press("cmd+e");
  await app.waitFor("label:完成");

  // Mod+F opens find bar inside DocumentCanvas.
  await app.keyboard.press("cmd+f");
  await app.waitFor("id:document-find-input");
  await app.keyboard.press("escape");
  await app.waitFor("id:document-find-input", { state: "gone" });

  // Cmd+Alt+F opens replace bar in edit mode.
  await app.keyboard.press("cmd+alt+f");
  await app.waitFor("id:document-replace-input");
  await app.keyboard.press("escape");
  await app.waitFor("id:document-replace-input", { state: "gone" });
});

test("sidebar nav rows omit redundant tooltips when expanded and show them when collapsed", async () => {
  const app = await openKanon("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
  });
  await app.waitFor("id:nav-即将到来");
  const expandedWidth = app.layout("id:nav-即将到来")!.width;

  // Expanded sidebar row: hovering must not show a redundant Tooltip.
  expect(app.texts("text:即将到来").length).toBe(1);
  await app.hover("id:nav-即将到来");
  await app.wait(1000);
  expect(app.texts("text:即将到来").length).toBe(1);

  // Move pointer away, collapse sidebar, then hover: tooltip must show.
  await app.hover("id:window-topbar");
  await app.keyboard.press("cmd+\\");
  await app.waitUntil(
    () => (app.layout("id:nav-即将到来")?.width ?? expandedWidth) < expandedWidth,
    { timeout: 2000 },
  );
  expect(app.texts("text:即将到来").length).toBe(0);
  await app.hover("id:nav-即将到来");
  await app.waitFor("text:即将到来");
  expect(app.texts("text:即将到来").length).toBe(1);

  // Move pointer away, re-expand sidebar, then hover: redundant Tooltip disappears again.
  await app.hover("id:window-topbar");
  await app.keyboard.press("cmd+\\");
  await app.waitUntil(() => (app.layout("id:nav-即将到来")?.width ?? 0) >= expandedWidth, {
    timeout: 2000,
  });
  expect(app.texts("text:即将到来").length).toBe(1);
  await app.hover("id:nav-即将到来");
  await app.wait(1000);
  expect(app.texts("text:即将到来").length).toBe(1);
});
