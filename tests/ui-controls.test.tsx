import { expect, open, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

const HARNESS = "./ui-controls.harness.tsx";

test("ui icons: all 60 SVG variants mount cleanly without missing icons", async () => {
  const app = await open(HARNESS, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:icon-gallery");
  expect(app.texts("id:icon-count")[0]).toBe("60");
  expect(app.shows("id:icon-brand")).toBe(true);
  expect(app.shows("id:icon-sidebar")).toBe(true);
  expect(app.shows("id:icon-starFilled")).toBe(true);
  expect(app.shows("id:icon-more")).toBe(true);
  expect(app.shows("id:drag-preview-capsule")).toBe(true);
});

test("ui controls: buttons, field validation, switch, checkbox, task circle, tabs, and overlays", async () => {
  const app = await open(HARNESS, {
    width: 1280,
    height: 900,
    platform: "macos",
    reducedMotion: false,
  });
  await app.waitFor("id:controls-panel");

  // Buttons & disabled guard.
  await app.press("id:btn-primary");
  expect(app.texts("id:press-count")[0]).toBe("1");
  expect(app.texts("id:last-action")[0]).toBe("primary");
  let disabledThrew = false;
  try {
    await app.press("id:btn-disabled");
  } catch {
    disabledThrew = true;
  }
  expect(disabledThrew).toBe(true);
  expect(app.texts("id:last-action")[0]).toBe("primary");

  // Field validation on submit.
  await app.type("label:任务名称", "测试标题");
  await app.submit("label:任务名称");
  await app.waitUntil(() => app.texts("id:last-action")[0] === "submit:测试标题");

  // Switch, InlineCheckbox, TaskCircle.
  await app.press("label:启用提醒");
  expect(app.texts("id:switch-val")[0]).toBe("true");
  await app.press("label:清单项");
  expect(app.texts("id:checkbox-val")[0]).toBe("true");
  await app.press("id:task-circle");
  expect(app.texts("id:task-done-val")[0]).toBe("true");

  // Tabs / SegmentedControl / SectionTabs / NavTabs.
  await app.press("label:看板 >> nth=0");
  expect(app.texts("id:segment-track-val")[0]).toBe("board");
  await app.press("label:高优先级");
  expect(app.texts("id:segment-pill-val")[0]).toBe("high");
  await app.press("label:任务列表");
  expect(app.texts("id:section-tab-val")[0]).toBe("tasks");
  await app.press("label:外观");
  expect(app.texts("id:nav-tab-val")[0]).toBe("appearance");

  // Select.
  await app.press("id:accent-select");
  await app.waitFor("text:钴蓝");
  await app.press("text:钴蓝");
  expect(app.texts("id:select-value")[0]).toBe("cobalt");

  // Menu & item select, plus Submenu cascade and Escape dismissal.
  await app.press("label:操作菜单");
  await app.waitFor("text:重命名");
  await app.press("text:重命名");
  expect(app.texts("id:last-action")[0]).toBe("menu-rename");

  await app.press("label:操作菜单");
  await app.waitFor("text:移动");
  await app.press("text:移动");
  await app.waitFor("text:移到今天");
  await app.press("text:移到今天");
  expect(app.texts("id:last-action")[0]).toBe("submenu-today");

  // ContextMenu right-click open & select.
  await app.rightClick("id:ctx-target");
  await app.waitFor("text:复制链接");
  await app.press("text:复制链接");
  expect(app.texts("id:last-action")[0]).toBe("ctx-copy");

  // Popover open & Escape dismissal.
  await app.press("label:打开浮层");
  await app.waitFor("text:浮层内容");
  await app.keyboard.press("escape");
  await app.waitFor("text:浮层内容", { state: "gone" });

  // Dialog open & Escape dismissal.
  await app.press("label:打开对话框");
  await app.waitFor("role:dialog[新建示例]");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[新建示例]", { state: "gone" });

  // Sheet open & Escape dismissal.
  await app.press("label:打开侧面板");
  await app.waitFor("text:侧面板内容");
  await app.keyboard.press("escape");
  await app.waitFor("text:侧面板内容", { state: "gone" });

  // Command / SearchDialog open, query, Escape clears then closes.
  await app.press("label:打开搜索");
  await app.waitFor("role:dialog[全局搜索]");
  await app.type("label:搜索工作区", "设置");
  await app.keyboard.press("escape");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[全局搜索]", { state: "gone" });

  // DrawerShell open & Escape dismissal.
  await app.press("label:打开抽屉");
  await app.waitFor("id:sample-drawer");
  await app.keyboard.press("escape");
  await app.waitFor("id:sample-drawer", { state: "gone" });

  // AlertDialog confirmation (destructive).
  app.onDialog(() => "删除");
  await app.press("label:触发确认框");
  await app.waitUntil(() => app.texts("id:alert-result")[0] === "confirmed");
});

test("ui theme reactivity: light, dark, accent, density, and reduced motion", async () => {
  const app = await open(HARNESS, {
    width: 1280,
    height: 900,
    platform: "macos",
    colorScheme: "light",
    reducedMotion: true,
  });
  await app.waitFor("id:harness-topbar");
  expect(app.viewStyle("id:harness-topbar")?.backgroundColor).toBe("#eceee7ff");

  await app.press("id:btn-theme-dark");
  await app.waitUntil(
    () => app.viewStyle("id:harness-topbar")?.backgroundColor === "#11120fff",
  );
  await app.press("id:btn-theme-light");
  await app.waitUntil(
    () => app.viewStyle("id:harness-topbar")?.backgroundColor === "#eceee7ff",
  );

  await app.press("id:btn-accent-cobalt");
  await app.waitUntil(
    () => app.viewStyle("id:btn-primary")?.backgroundColor === "#3b82f6ff",
  );

  await app.press("id:btn-density-compact");
  expect(app.texts("id:density-val")[0]).toBe("compact");

  // TaskCircle works cleanly under reducedMotion.
  await app.press("id:task-circle");
  expect(app.texts("id:task-done-val")[0]).toBe("true");
});

test("stores: workspace single-acquisition reactivity, TabStrip rules, and shell state", async () => {
  const ctx = createIsolatedWorkspace("kanon-ui-stores");
  const app = await ctx.openApp(HARNESS, {
    platform: "macos",
    clockTime: floatingLocalTimeMs("2026-11-20 09:00"),
  });
  await app.waitFor("id:btn-run-workspace");

  await app.press("id:btn-run-workspace");
  await app.waitUntil(() => app.texts("id:store-report")[0] !== "{}", { timeout: 5000 });
  const wsReport = JSON.parse(app.texts("id:store-report")[0]!) as Record<string, unknown>;
  expect(wsReport.ready).toBe(true);
  expect(wsReport.sameInstance).toBe(true);
  expect(wsReport.initCount).toBe(1);
  expect(wsReport.hasPath).toBe(true);

  // Verify single-acquisition Rust Accessor -> JSX computed propagation on next turn.
  const revBefore = Number(wsReport.revBefore ?? 0);
  await app.waitUntil(() => Number(app.texts("id:live-rev")[0] ?? "0") > revBefore, {
    timeout: 3000,
  });
  await app.waitUntil(() => Number(app.texts("id:live-editor-rev")[0] ?? "0") > 0, {
    timeout: 3000,
  });
  await app.waitUntil(() => app.texts("id:live-clock")[0] === "2026-11-20 10:45", {
    timeout: 3000,
  });
  expect(app.texts("id:live-inbox")[0]).toBe("1");
  expect(app.texts("id:live-carryover")[0]).toBe("1");
  expect(app.texts("id:live-projects")[0]).toBe("1");
  expect(app.texts("id:live-favorites")[0]).toBe("1");
  expect(app.texts("id:live-tasks")[0]).toBe("2");

  await app.press("id:btn-dispose-workspace");

  await app.press("id:btn-run-tabstrip");
  await app.waitUntil(() => (app.texts("id:store-report")[0] ?? "").includes("closedPinned"));
  const tabReport = JSON.parse(app.texts("id:store-report")[0]!) as Record<string, unknown>;
  expect(tabReport.closedPinned).toBe(false);
  expect(tabReport.moved).toBe(true);
  expect(tabReport.activeAfterReorder).toBe(tabReport.initialActiveId);
  expect(tabReport.backOk).toBe(true);
  expect(tabReport.forwardOk).toBe(true);
  expect(tabReport.afterProjectRemoval).toBe("tasks");
  expect(tabReport.reopenedLive).toBe(true);
  expect(tabReport.reopenedRoute).toEqual({ kind: "document", id: 34 });
  expect(tabReport.openedAfterPin).toBe(2);

  await app.press("id:btn-run-shell");
  await app.waitUntil(() => (app.texts("id:store-report")[0] ?? "").includes("narrowSidebarDrawer"));
  const shellReport = JSON.parse(app.texts("id:store-report")[0]!) as Record<string, unknown>;
  expect(shellReport.narrowSidebarDrawer).toBe(true);
  expect(shellReport.narrowSidebarCollapsed).toBe(true);
  expect(shellReport.narrowPanelDrawer).toBe(true);
  expect(shellReport.panelDrawerAfterClose).toBe(false);
  expect(shellReport.modalOpen).toBe(true);
  expect(shellReport.modalAfterClose).toBe(false);
  expect(shellReport.currentSettings).toBe("appearance");
  expect(shellReport.density).toBe("compact");
});
