import { expect, test } from "nsh/test";
import { openKanon } from "./support/workspace.ts";

const HARNESS = "./ui-controls.harness.tsx";

test("ui icons: all 60 SVG variants mount cleanly without missing icons", async () => {
  const app = await openKanon(HARNESS, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:icon-gallery");
  expect(app.texts("id:icon-count")[0]).toBe("60");
  expect(app.shows("id:icon-brand")).toBe(true);
  expect(app.shows("id:icon-sidebar")).toBe(true);
  expect(app.shows("id:icon-starFilled")).toBe(true);
  expect(app.shows("id:icon-more")).toBe(true);
  expect(app.shows("id:drag-preview-capsule")).toBe(true);
});

test("ui controls: buttons, field validation, switch, checkbox, task circle, tabs, and overlays", async () => {
  const app = await openKanon(HARNESS, {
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

  // Field validation & dynamic error description binding.
  await app.press("id:btn-trigger-field-error");
  await app.waitFor("text:请输入名称。");
  expect(app.accessibility("label:任务名称")?.description).toContain("请输入名称。");
  await app.type("label:任务名称", "测试标题");
  await app.submit("label:任务名称");
  await app.waitUntil(() => app.texts("id:last-action")[0] === "submit:测试标题");

  // DatePicker clear & pick.
  expect(app.texts("id:date-val")[0]).toBe("2026-11-20");
  await app.press("label:清除测试日期");
  await app.waitUntil(() => app.texts("id:date-val")[0] === "none");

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

  // Popover open, trigger selected state, toggle close, reopen & Escape dismissal.
  await app.press("label:打开浮层");
  await app.waitFor("text:浮层内容");
  expect(app.accessibility("label:打开浮层")?.selected).toBe(true);
  await app.press("label:打开浮层");
  await app.waitFor("text:浮层内容", { state: "gone" });
  expect(app.accessibility("label:打开浮层")?.selected).toBe(false);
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

  // AlertDialog confirmation (destructive) via confirmAction and AlertDialog.show facade.
  app.onDialog(() => "删除");
  await app.press("label:触发确认框");
  await app.waitUntil(() => app.texts("id:alert-result")[0] === "confirmed");
  app.onDialog(() => "继续");
  await app.press("id:btn-alert-dialog-show");
  await app.waitUntil(() => app.texts("id:alert-result")[0] === "show-confirmed");

  // Non-prose Field accepts autoCorrect={false} and spellCheck={false}.
  await app.type("id:non-prose-field", "nsh-0.12");
  expect(app.value("id:non-prose-field")).toBe("nsh-0.12");
});

test("ui motion: reducedMotion opens and dismisses dialogs, popovers, and task checks cleanly", async () => {
  const app = await openKanon(HARNESS, {
    width: 1280,
    height: 900,
    platform: "macos",
    reducedMotion: true,
  });
  await app.waitFor("id:controls-panel");

  await app.press("id:task-circle");
  expect(app.texts("id:task-done-val")[0]).toBe("true");

  await app.press("label:打开浮层");
  await app.waitFor("text:浮层内容");
  await app.keyboard.press("escape");
  await app.waitFor("text:浮层内容", { state: "gone" });

  await app.press("label:打开对话框");
  await app.waitFor("role:dialog[新建示例]");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[新建示例]", { state: "gone" });
});
