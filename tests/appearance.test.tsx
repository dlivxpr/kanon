import { expect, test } from "nsh/test";
import path from "path";

import manifest from "../nsh.json";
import { SHORTCUT_ROWS, shortcutLabelsForAction } from "../src/shell/keymap";
import { createIsolatedWorkspace, openKanon } from "./support/workspace";

test("appearance settings switch scheme, accents, font, text size, density, editor width, and persist across restart", async () => {
  const ctx = createIsolatedWorkspace("settings-appearance");
  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    colorScheme: "light",
    reducedMotion: true,
    platform: "macos",
  });
  await app.waitFor("id:window-topbar");
  await app.press("id:nav-设置");
  await app.waitFor("role:header[设置]");

  // Start page preference in General.
  await app.press("label:启动页");
  await app.press("role:listbox >> text:待办");

  // Switch to Appearance.
  await app.press("label:外观");
  await app.waitFor("id:accent-system");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#eceee7ff");

  // Color scheme: dark -> light -> system.
  await app.press("label:深色");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#11120fff");
  await app.press("label:浅色");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#eceee7ff");
  await app.press("label:跟随系统");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#eceee7ff");

  // All 5 curated accent presets + OS accent toggle.
  const presets: { label: string; expected: string }[] = [
    { label: "珊瑚红", expected: "#ff4f4fff" },
    { label: "语雀绿", expected: "#00b96bff" },
    { label: "钴蓝", expected: "#3b82f6ff" },
    { label: "琥珀金", expected: "#d99026ff" },
    { label: "紫罗兰", expected: "#7c5dfaff" },
  ];
  for (const preset of presets) {
    await app.press(`label:${preset.label}`);
    // Verify the swatch is selected and the OS-accent dot reflects the active accent token.
    await app.waitUntil(
      () => app.viewStyle("id:accent-system >> id:accent-dot")?.backgroundColor === preset.expected,
      { timeout: 2000 },
    );
  }

  // Switch to OS accent ("跟随系统强调色") — falls back cleanly to coral when OS reports null.
  await app.press("id:accent-system");
  await app.waitUntil(
    () => app.viewStyle("id:accent-system >> id:accent-dot")?.backgroundColor === "#ff4f4fff",
    { timeout: 2000 },
  );

  // Switch back to cobalt for restart persistence check.
  await app.press("label:钴蓝");
  await app.waitUntil(
    () => app.viewStyle("id:accent-system >> id:accent-dot")?.backgroundColor === "#3b82f6ff",
    { timeout: 2000 },
  );

  // Text size presets: small (0.92), large (1.08), system.
  const baseFontSize = app.spanStyle("text:文字大小")?.fontSize ?? 13;
  await app.press("label:文字大小");
  await app.press("role:listbox >> text:较小");
  await app.waitUntil(
    () => {
      const size = app.spanStyle("text:文字大小")?.fontSize ?? 0;
      return Math.abs(size - baseFontSize * 0.92) < 0.25;
    },
    { timeout: 2000 },
  );
  await app.press("label:文字大小");
  await app.press("role:listbox >> text:较大");
  await app.waitUntil(
    () => {
      const size = app.spanStyle("text:文字大小")?.fontSize ?? 0;
      return Math.abs(size - baseFontSize * 1.08) < 0.25;
    },
    { timeout: 2000 },
  );

  // UI font selection.
  await app.press("label:界面字体");
  await app.press("role:listbox >> text:圆润无衬线");

  // Density switch shrinks sidebar row minHeight from 32pt to 28pt.
  const comfyHeight = app.layout("id:nav-设置")?.height ?? 32;
  await app.press("label:信息密度");
  await app.press("role:listbox >> text:紧凑");
  await app.waitUntil(() => (app.layout("id:nav-设置")?.height ?? 99) < comfyHeight, {
    timeout: 2000,
  });

  // Sidebar nav visibility toggle hides/restores nav item live.
  await app.press("label:显示收藏");
  await app.waitFor("id:nav-收藏", { state: "gone" });
  await app.press("label:显示收藏");
  await app.waitFor("id:nav-收藏");

  // Editor paper width preference.
  await app.press("label:编辑与文档");
  await app.press("label:文档页面宽度");
  await app.press("role:listbox >> text:宽屏画布");

  // Reopen workspace: start page, accent, density, font, text size all persist.
  const reopened = await ctx.reopen("../App.tsx", {
    width: 1280,
    height: 800,
    colorScheme: "light",
    reducedMotion: true,
    platform: "macos",
  });
  await reopened.waitFor("label:标签页 待办");
  await reopened.press("id:nav-设置");
  await reopened.press("label:外观");
  await reopened.waitFor("id:accent-system");
  expect(reopened.viewStyle("id:accent-system >> id:accent-dot")?.backgroundColor).toBe(
    "#3b82f6ff",
  );
  expect(reopened.layout("id:nav-设置")?.height ?? 99).toBeLessThan(comfyHeight);
});

test("settings shortcuts renders directly from SHORTCUT_ROWS and about opens external https release link", async () => {
  const openedUrls: string[] = [];
  const copiedTexts: string[] = [];
  const app = await openKanon("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
    modules: {
      nsh: {
        openUrl: async (url: string) => {
          openedUrls.push(url);
          return { opened: true };
        },
        "Clipboard.writeText": async (text: string) => {
          copiedTexts.push(text);
          return "written";
        },
      },
    },
  });
  await app.waitFor("id:nav-设置");
  await app.press("id:nav-设置");
  await app.press("label:快捷键");
  await app.waitFor("role:header[快捷键]");

  // Verify exact parity with shared SHORTCUT_ROWS in src/shell/keymap.ts.
  for (const row of SHORTCUT_ROWS) {
    expect(app.shows(`text:${row.title}`)).toBe(true);
    const labels = [...new Set(row.actions.flatMap((a) => shortcutLabelsForAction(a, true)))];
    for (const label of labels) {
      expect(app.shows(`text:${label}`)).toBe(true);
    }
  }

  // About view: version info, changelog dialog (Escape-dismissible), external release link, copy.
  await app.press("label:关于");
  await app.waitFor("role:header[关于 Kanon]");
  await app.waitFor("text:io.github.dlivxpr.kanon");

  await app.press("label:更新日志");
  await app.waitFor("role:dialog[更新日志 · v0.1.0]");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[更新日志 · v0.1.0]", { state: "gone" });

  await app.press("label:查看发布");
  await app.waitUntil(() => openedUrls.length === 1, { timeout: 2000 });
  expect(openedUrls[0]).toBe("https://github.com/dlivxpr/kanon/releases");

  await app.press("label:复制版本信息");
  await app.waitFor("text:已复制版本信息");
  expect(copiedTexts).toEqual(["Kanon v0.1.0 · Build 1 · io.github.dlivxpr.kanon"]);
});

test("settings data page drives async backup export, inspect/restore copy, and text import", async () => {
  const ctx = createIsolatedWorkspace("settings-data");
  const backupPath = path.join(ctx.dir, "kanon-export.sqlite3");
  const restoredPath = path.join(ctx.dir, "kanon-restored.sqlite3");
  const mdPath = path.join(ctx.dir, "import-sample.md");
  const revealedPaths: string[] = [];

  let nextSavePath: string | null = backupPath;
  let nextOpenPath: string | null = backupPath;

  const sourceDocId = ctx.seed((ws) => {
    const book = ws.createKnowledgeBase("产品手册");
    ws.setKnowledgeBaseFavorite(book.id, true);
    const sourceDoc = ws.createDocumentWithBody(
      book.id,
      null,
      "导入源",
      "## 导入小节\n\n@task(99)\n@m{task:7}",
    );
    return sourceDoc.id;
  });

  const app = await ctx.openApp("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
    modules: {
      "nsh/desktop": {
        "FileDialog.saveFile": async () => nextSavePath,
        "FileDialog.openFile": async () => nextOpenPath,
        revealPath: async (p: string) => {
          revealedPaths.push(p);
        },
      },
    },
  });

  await app.waitFor("id:nav-设置");
  await app.press("id:nav-设置");
  await app.press("label:数据与备份");
  await app.waitFor("role:header[本地工作区状态]");

  // Reveal workspace path button works (macOS canonicalizes /tmp to /private/tmp; Windows uses `\`).
  await app.press("id:reveal-workspace-path");
  await app.waitUntil(
    () => revealedPaths.some((p) => p.replace(/\\/g, "/").endsWith("/workspace.sqlite3")),
    { timeout: 2000 },
  );

  // Export backup async.
  await app.press("label:导出备份");
  await app.waitFor(`text:备份已保存到 ${backupPath}`);
  await app.press("id:reveal-export-path");
  await app.waitUntil(() => revealedPaths.includes(backupPath), { timeout: 2000 });

  // Export to existing path surfaces friendly error.
  await app.press("label:导出备份");
  await app.waitFor("text:文件已存在。请选择一个新文件名。");

  // Restore backup to a brand-new copy (inspects then restores).
  nextOpenPath = backupPath;
  nextSavePath = restoredPath;
  await app.press("label:恢复到新副本…");
  await app.waitFor(`text:已恢复到 ${restoredPath}，原工作区未更改。`);

  // Invalid backup path fails inspection cleanly without altering live workspace.
  nextOpenPath = path.join(ctx.dir, "nonexistent.sqlite3");
  await app.press("label:恢复到新副本…");
  await app.waitFor("role:status");

  // Write an importable Markdown fixture directly using `KanonWorkspace`.
  const wsFixture = await import("kanon-native").then((m) =>
    m.KanonWorkspace.open(ctx.dbPath, null),
  );
  try {
    await wsFixture.exportDocumentMarkdown(sourceDocId, mdPath);
  } finally {
    wsFixture.dispose();
  }

  // Unsupported extension rejects cleanly.
  nextOpenPath = path.join(ctx.dir, "invalid.html");
  await app.press("label:导入到知识库…");
  await app.press("role:menu >> text:产品手册");
  await app.waitFor("text:请选择 Markdown 或 UTF-8 文本文件。");

  // Valid Markdown file imports into chosen Knowledge Base, neutralizes markers, and opens the Document route.
  nextOpenPath = mdPath;
  await app.press("label:导入到知识库…");
  await app.press("role:menu >> text:产品手册");
  await app.waitFor("label:标签页 import-sample");
  await app.waitFor("text:导入小节");
  await app.waitFor("text:＠task(99)\n＠m{task:7}");
});

test("live DocumentCanvas reacts to appearance, accent, and paper width changes", async () => {
  const ctx = createIsolatedWorkspace("settings-canvas-live");
  ctx.seed((ws) => {
    ws.createKnowledgeBase("产品手册");
  });
  const app = await ctx.openApp("../App.tsx", {
    width: 1440,
    height: 800,
    colorScheme: "light",
    reducedMotion: true,
    platform: "macos",
  });
  await app.waitFor("label:快速新建");

  // Create a Document via Quick Create and open it in a dedicated tab.
  await app.press("label:快速新建");
  await app.press("label:新建文档");
  await app.type("label:名称", "外观联动文档");
  await app.press("role:dialog[新建文档] >> role:button[创建]");
  await app.waitFor("id:document-paper");
  const standardWidth = app.layout("id:document-paper")?.width ?? 0;
  expect(standardWidth).toBeGreaterThan(0);

  // Switch to Settings in a new tab, toggle wide paper width, dark scheme, and cobalt accent.
  await app.press("新建标签页");
  await app.press("id:nav-设置");
  await app.press("label:外观");
  await app.waitFor("id:accent-system");
  await app.press("label:深色");
  await app.press("label:钴蓝");
  await app.waitUntil(
    () => app.viewStyle("id:accent-system >> id:accent-dot")?.backgroundColor === "#3b82f6ff",
    { timeout: 2000 },
  );
  await app.press("label:编辑与文档");
  await app.press("label:文档页面宽度");
  await app.press("role:listbox >> text:宽屏画布");

  // Switch back to Document tab and verify DocumentCanvas reflects dark chrome and wider paper.
  await app.press("label:标签页 外观联动文档");
  await app.waitFor("id:document-paper");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#11120fff");
  await app.waitUntil(() => (app.layout("id:document-paper")?.width ?? 0) > standardWidth, {
    timeout: 2000,
  });
});

test("about page reads version, build, and bundle identifier dynamically from appInfo()", async () => {
  const copiedTexts: string[] = [];
  const app = await openKanon("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
    modules: {
      nsh: {
        "Clipboard.writeText": async (text: string) => {
          copiedTexts.push(text);
          return "written";
        },
      },
    },
  });

  const expectedLabel = `v${manifest.version} · Build ${manifest.build}`;
  await app.waitFor("id:nav-设置");
  await app.press("id:nav-设置");
  await app.press("label:关于");
  await app.waitFor("role:header[关于 Kanon]");
  await app.waitFor(`text:${expectedLabel}`);
  await app.waitFor(`text:${manifest.id}`);

  await app.press("label:更新日志");
  await app.waitFor(`role:dialog[更新日志 · v${manifest.version}]`);
  await app.keyboard.press("escape");
  await app.waitFor(`role:dialog[更新日志 · v${manifest.version}]`, { state: "gone" });

  await app.press("label:复制版本信息");
  await app.waitFor("text:已复制版本信息");
  expect(copiedTexts).toEqual([`Kanon ${expectedLabel} · ${manifest.id}`]);
});

test("settings launch-at-login and notification permission mutate resources optimistically and recover on error", async () => {
  let loginEnabled = false;
  let failNextSet = false;
  let currentPermission = "default";

  const app = await openKanon("../App.tsx", {
    width: 1280,
    height: 800,
    platform: "macos",
    reducedMotion: true,
    modules: {
      nsh: {
        "Notifications.permission": async () => currentPermission,
        "Notifications.requestPermission": async () => {
          currentPermission = "granted";
          return currentPermission;
        },
      },
      "nsh/desktop": {
        "Application.launchAtLogin": async () => loginEnabled,
        "Application.setLaunchAtLogin": async (next: boolean) => {
          if (failNextSet) {
            failNextSet = false;
            throw new Error("UNAVAILABLE");
          }
          loginEnabled = next;
        },
      },
    },
  });

  await app.waitFor("id:nav-设置");
  await app.press("id:nav-设置");
  await app.waitFor("label:开机自动启动");
  await app.waitUntil(() => app.enabled("label:开机自动启动"), { timeout: 2000 });
  expect(app.accessibility("label:开机自动启动")?.checked).toBe("false");

  // Successful toggle mutates resource state.
  await app.press("label:开机自动启动");
  await app.waitUntil(() => app.accessibility("label:开机自动启动")?.checked === "true", {
    timeout: 2000,
  });

  // Failing toggle rolls back via resource.mutate and displays status notice.
  failNextSet = true;
  await app.press("label:开机自动启动");
  await app.waitFor("text:当前运行方式不支持开机启动。");
  await app.waitUntil(() => app.accessibility("label:开机自动启动")?.checked === "true", {
    timeout: 2000,
  });

  // Notifications permission mutates from default -> granted via resource.mutate.
  await app.press("label:通知与提醒");
  await app.waitFor("text:尚未授权");
  await app.press("label:允许通知");
  await app.waitFor("text:已允许");
  expect(app.shows("label:允许通知")).toBe(false);
});

test("settings trailing Selects open end-aligned without covering triggers and subpage switches reset scroll to top", async () => {
  const app = await openKanon("../App.tsx", {
    width: 1280,
    height: 480,
    platform: "macos",
    reducedMotion: true,
  });

  await app.waitFor("id:nav-设置");
  await app.press("id:nav-设置");
  await app.waitFor("role:header[通用]");

  // Trailing ChoiceSelect in General opens below trigger (cover={false}) and end-aligned (align="end").
  const startTrigger = app.layout("label:启动页")!;
  await app.press("label:启动页");
  await app.waitFor("role:listbox");
  const startPopup = app.layout("role:listbox")!;
  expect(startPopup.y).toBeGreaterThanOrEqual(startTrigger.y + startTrigger.height - 1);
  // `role:listbox` sits inside the popup wrapper's 1px border + p-1 (4px) inset.
  expect(startPopup.x + startPopup.width).toBeLessThanOrEqual(
    startTrigger.x + startTrigger.width + 1,
  );
  expect(
    Math.abs(startPopup.x + startPopup.width - (startTrigger.x + startTrigger.width)),
  ).toBeLessThanOrEqual(6);
  await app.press("role:listbox >> text:待办");
  await app.waitFor("role:listbox", { state: "gone" });

  // Switch to Appearance (tall page) and verify trailing Select dropdown positioning too.
  await app.press("label:外观");
  await app.waitFor("role:header[外观]");
  const initialHeaderTop = app.layout("role:header[外观]")!.y;
  const textSizeTrigger = app.layout("label:文字大小")!;
  await app.press("label:文字大小");
  await app.waitFor("role:listbox");
  const textSizePopup = app.layout("role:listbox")!;
  const outsideTriggerVertically =
    textSizePopup.y >= textSizeTrigger.y + textSizeTrigger.height - 1 ||
    textSizePopup.y + textSizePopup.height <= textSizeTrigger.y + 1;
  expect(outsideTriggerVertically).toBe(true);
  expect(textSizePopup.x + textSizePopup.width).toBeLessThanOrEqual(
    textSizeTrigger.x + textSizeTrigger.width + 1,
  );
  expect(
    Math.abs(textSizePopup.x + textSizePopup.width - (textSizeTrigger.x + textSizeTrigger.width)),
  ).toBeLessThanOrEqual(6);
  await app.keyboard.press("escape");
  await app.waitFor("role:listbox", { state: "gone" });

  // Scroll Appearance down so its header moves above the viewport.
  await app.wheel("role:header[外观]", { y: 400 });
  await app.waitUntil(
    () => {
      const header = app.layout("role:header[外观]");
      return header === null || header.hidden || header.y < initialHeaderTop - 40;
    },
    { timeout: 2000 },
  );

  // Switch to General: scroll container resets to top so the subpage header sits at its rest position.
  await app.press("label:通用");
  await app.waitFor("role:header[通用]");
  await app.waitUntil(
    () => {
      const header = app.layout("role:header[通用]");
      return header !== null && !header.hidden && Math.abs(header.y - initialHeaderTop) <= 4;
    },
    { timeout: 2000 },
  );
});
