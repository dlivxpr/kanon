import { expect, open, test } from "nsh/test";

test("workbench global shortcuts control palette, tabs, sidebar, panel, and settings", async () => {
  const app = await open("../App.tsx", { width: 1280, height: 800, platform: "macos" });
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
  await app.waitUntil(
    () => (app.layout("id:nav-今天")?.width ?? 0) >= expandedSidebar.width,
    { timeout: 2000 },
  );

  // Mod+, opens Settings.
  await app.keyboard.press("cmd+,");
  await app.waitFor("label:标签页 设置");
});

test("document-scoped shortcuts mod+e, mod+f, and cmd+alt+f control read/edit and find/replace", async () => {
  const app = await open("../App.tsx", { width: 1280, height: 800, platform: "macos" });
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

test("native TSX drag-and-drop reorders tabs while preserving active tab identity", async () => {
  const app = await open("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("id:tab-chip-1");

  await app.press("新建标签页");
  await app.waitFor("id:tab-chip-2");
  await app.press("id:nav-待办");
  await app.waitFor("label:标签页 待办");

  const firstBefore = app.layout("id:tab-chip-1")!;
  const secondBefore = app.layout("id:tab-chip-2")!;
  expect(firstBefore.x).toBeLessThan(secondBefore.x);

  // Drag tab 2 onto tab 1's left half to move tab 2 before tab 1.
  await app.drag("id:tab-chip-2", "id:tab-chip-1", { hold: 50 });

  await app.waitUntil(() => {
    const firstAfter = app.layout("id:tab-chip-1");
    const secondAfter = app.layout("id:tab-chip-2");
    return Boolean(firstAfter && secondAfter && secondAfter.x < firstAfter.x);
  });

  // Active tab identity remains tab 2 ("待办").
  expect(app.shows("id:tasks-list")).toBe(true);
});
