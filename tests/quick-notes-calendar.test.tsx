import { expect, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

const START_MS = floatingLocalTimeMs("2026-11-20 09:00");

test("Quick Notes: capture, mod+enter focus-within shortcut, tags, checklist, pin, filter, layout, and restart persistence", async () => {
  const ctx = createIsolatedWorkspace("kanon-quick-notes-core");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });

  await app.waitFor("id:nav-小记");
  await app.press("id:nav-小记");
  await app.waitFor("id:quick-notes-heading");

  // Pressing mod+enter outside the composer must NOT publish.
  await app.type("label:小记正文", "第一条灵感\n- [ ] 核对方案");
  await app.type("label:小记标签", "设计, #产品，复盘");
  await app.type("label:搜索小记或标签", " ");
  await app.clear("label:搜索小记或标签");
  await app.keyboard.press("cmd+enter");
  expect(app.shows("第一条灵感")).toBe(false);

  // Focusing the composer and pressing mod+enter publishes with parsed tags.
  await app.type("label:小记正文", "第一条灵感\n- [ ] 核对方案");
  await app.keyboard.press("cmd+enter");
  await app.waitFor("text:第一条灵感");
  await app.waitFor("text:#设计");
  await app.waitFor("text:#产品");
  await app.waitFor("text:#复盘");

  // Publish a second note via the publish button.
  await app.type("label:小记正文", "第二条置顶候选");
  await app.type("label:小记标签", "随手记");
  await app.press("id:publish-note");
  await app.waitFor("text:第二条置顶候选");

  // Toggle checklist line on note 1.
  await app.press("label:核对方案");

  // Pin note 1 (moves it ahead of newer note 2) and verify trigger open state.
  await app.press("label:小记操作 1");
  await app.waitFor("text:置顶");
  expect(app.accessibility("label:小记操作 1")?.expanded).toBe(true);
  expect(app.accessibility("label:小记操作 1")?.selected).toBe(true);
  await app.press("text:置顶");
  await app.waitFor("text:已置顶");
  expect(app.accessibility("label:小记操作 1")?.expanded).toBe(false);
  expect(app.accessibility("label:小记操作 1")?.selected).toBe(false);
  await app.waitUntil(() => {
    const first = app.layout("text:第一条灵感");
    const second = app.layout("text:第二条置顶候选");
    return Boolean(first && second && first.y < second.y);
  });

  // Unpin and re-pin note 1 to confirm toggle behavior.
  await app.press("label:小记操作 1");
  await app.press("text:取消置顶");
  await app.waitUntil(() => {
    const first = app.layout("text:第一条灵感");
    const second = app.layout("text:第二条置顶候选");
    return Boolean(first && second && second.y < first.y);
  });
  await app.press("label:小记操作 1");
  await app.press("text:置顶");
  await app.waitFor("text:已置顶");

  // Filter by content and by tag, plus empty match state.
  await app.type("label:搜索小记或标签", "随手记");
  await app.waitFor("text:第二条置顶候选");
  expect(app.shows("第一条灵感")).toBe(false);

  await app.type("label:搜索小记或标签", "不存在的关键词");
  await app.waitFor("text:没有匹配的小记");

  await app.clear("label:搜索小记或标签");
  await app.waitFor("text:第一条灵感");

  // Switch layout to 网格 (persists across restarts).
  await app.press("label:网格");

  // Trash note 2.
  await app.press("label:小记操作 2");
  await app.press("text:移入回收站");
  await app.waitFor("text:第二条置顶候选", { state: "gone" });

  // Reopen the same SQLite workspace and verify persistence.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });
  await reopened.press("id:nav-小记");
  await reopened.waitFor("id:quick-notes-heading");
  await reopened.waitFor("text:第一条灵感");
  await reopened.waitFor("text:已置顶");
  await reopened.waitFor("text:#设计");
  expect(reopened.shows("第二条置顶候选")).toBe(false);

  // Confirm 网格 layout preference persisted.
  expect(reopened.accessibility("label:网格")?.selected).toBe(true);
});

test("Quick Notes: Escape cancels convert dialog, convert archives note, extract keeps note, focused route highlights note", async () => {
  const ctx = createIsolatedWorkspace("kanon-quick-notes-convert");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });

  // Create a target Knowledge Base first via quick create.
  await app.waitFor("label:快速新建");
  await app.press("label:快速新建");
  await app.press("role:dialog[快速新建] >> label:新建知识库");
  await app.waitFor("label:名称");
  await app.type("label:名称", "笔记知识库");
  await app.press("role:dialog[新建知识库] >> role:button[创建]");
  await app.waitFor("text:笔记知识库");

  // Navigate to Quick Notes and publish two notes.
  await app.press("id:nav-小记");
  await app.waitFor("id:quick-notes-heading");
  await app.type("label:小记正文", "待转文档小记\n- [x] 已完成条目");
  await app.type("label:小记标签", "转化");
  await app.press("id:publish-note");
  await app.waitFor("text:待转文档小记");

  // Escape dismisses convert dialog without archiving.
  await app.press("label:小记操作 1");
  await app.press("text:转为知识库文档");
  await app.waitFor("role:dialog[转为知识库文档]");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[转为知识库文档]", { state: "gone" });
  expect(app.shows("待转文档小记")).toBe(true);

  // Extract as Task keeps the original Quick Note and opens Task Detail.
  await app.press("label:小记操作 1");
  await app.press("text:提取为任务");
  await app.waitFor("任务详情");
  await app.press("关闭任务详情");
  expect(app.shows("待转文档小记")).toBe(true);

  // Convert into the Knowledge Base Document — archives original Quick Note.
  await app.press("label:小记操作 1");
  await app.press("text:转为知识库文档");
  await app.waitFor("role:dialog[转为知识库文档]");
  await app.press("role:dialog[转为知识库文档] >> label:笔记知识库");
  await app.waitFor("label:标签页 待转文档小记");

  // Verify the original note moved to 已归档 and its checklist is read-only.
  await app.press("id:nav-小记");
  await app.waitFor("id:quick-notes-heading");
  expect(app.shows("id:quick-notes-list >> text:待转文档小记")).toBe(false);
  await app.press("label:已归档");
  await app.waitFor("id:quick-notes-list >> text:待转文档小记");
  await app.waitFor("text:已完成条目");

  // Open a focused single Quick Note route via the right panel recent notes list.
  await app.press("label:已归档");
  await app.type("label:小记正文", "聚焦查看小记");
  await app.press("id:publish-note");
  await app.waitFor("text:聚焦查看小记");

  await app.press("label:速记小记");
  await app.press("label:打开小记 聚焦查看小记");
  await app.waitFor("id:focused-quick-note");
  await app.waitFor("label:返回全部小记");
  await app.press("label:返回全部小记");
  await app.waitFor("id:quick-notes-list");

  // Reopen and confirm archived note and extracted task persisted.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });
  await reopened.press("id:nav-小记");
  await reopened.press("label:已归档");
  await reopened.waitFor("text:待转文档小记");
  await reopened.press("id:nav-待办");
  await reopened.waitFor("text:待转文档小记");
});

test("Calendar: range switching, period navigation, scheduled/due tasks, quick-add, task detail, and restart persistence", async () => {
  const ctx = createIsolatedWorkspace("kanon-calendar-core");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });

  // Seed one due-only task (no scheduled date) on 2026-11-22 via quick-create?
  // Create via Today first, then set due date in Task Detail.
  await app.waitFor("id:date-strip");
  await app.press("id:nav-日历");
  await app.waitFor("id:calendar");
  await app.waitFor("id:calendar-range");
  expect(app.count("id:calendar-range >> role:tab")).toBe(3);

  // Month range opens anchored on workspace clock (2026年11月).
  await app.waitFor("text:2026年11月");
  expect(app.count("id:calendar-weekdays >> text:周一")).toBe(1);
  const rangeBefore = app.layout("id:calendar-range");
  expect(rangeBefore).not.toBeNull();

  // Quick-add a scheduled task on 2026-11-20 (today).
  await app.press("label:2026-11-20 添加任务");
  await app.waitFor("id:calendar-add-2026-11-20");
  await app.type("id:calendar-add-2026-11-20 >> label:添加任务，回车保存", "日历评审会议");
  await app.press("id:calendar-add-submit");
  await app.waitFor("任务详情");
  await app.type("label:排期时间", "14:30");
  await app.press("关闭任务详情");
  await app.waitFor("id:calendar-day-2026-11-20 >> text:日历评审会议");
  await app.waitFor("id:calendar-day-2026-11-20 >> text:14:30");

  // Add a due-date-only task (clear schedule, set due to 2026-11-22).
  await app.press("label:2026-11-22 添加任务");
  await app.waitFor("id:calendar-add-2026-11-22");
  await app.type("id:calendar-add-2026-11-22 >> label:添加任务，回车保存", "提交季度报告");
  await app.press("id:calendar-add-submit");
  await app.waitFor("任务详情");
  await app.press("label:清除排期");
  await app.press("label:截止日");
  await app.waitFor("label:2026-11-22");
  await app.press("label:2026-11-22");
  await app.press("关闭任务详情");
  await app.waitFor("id:calendar-day-2026-11-22 >> text:截止 ");
  await app.waitFor("id:calendar-day-2026-11-22 >> text:提交季度报告");

  // Clicking a task chip opens Task Detail cleanly.
  await app.press("id:calendar-day-2026-11-20 >> label:打开任务 日历评审会议");
  await app.waitFor("任务详情");
  await app.press("关闭任务详情");

  // Switch to 周 range while anchored on 2026-11-20 (Monday-Sunday: 11月16日 — 11月22日).
  await app.press("label:范围 周");
  await app.waitFor("text:11月16日 — 11月22日");
  expect(app.shows("id:calendar-day-2026-11-20")).toBe(true);
  expect(app.shows("id:calendar-day-2026-11-22")).toBe(true);
  expect(app.shows("id:calendar-day-2026-11-23")).toBe(false);
  await app.press("label:下一期");
  await app.waitFor("text:11月23日 — 11月29日");
  await app.press("label:上一期");
  await app.waitFor("text:11月16日 — 11月22日");

  // Switch to 3 天 range (11月20日 — 11月22日).
  await app.press("label:范围 3 天");
  await app.waitFor("text:11月20日 — 11月22日");
  expect(app.shows("id:calendar-day-2026-11-19")).toBe(false);
  expect(app.shows("id:calendar-day-2026-11-20")).toBe(true);
  expect(app.shows("id:calendar-day-2026-11-22")).toBe(true);
  await app.press("label:下一期");
  await app.waitFor("text:11月23日 — 11月25日");

  // Step forward in month range across year boundary: 2026年11月 -> 2026年12月 -> 2027年1月 -> back.
  await app.press("label:范围 月");
  await app.waitFor("text:2026年11月");
  await app.press("label:下一期");
  await app.waitFor("text:2026年12月");
  await app.press("label:下一期");
  await app.waitFor("text:2027年1月");
  await app.press("label:上一期");
  await app.press("label:上一期");
  await app.waitFor("text:2026年11月");

  // Verify header remained cleanly mounted across all switches.
  const rangeAfter = app.layout("id:calendar-range");
  expect(rangeAfter).not.toBeNull();
  expect(rangeAfter!.y).toBe(rangeBefore!.y);

  // Switch back to month and reopen the same SQLite workspace to verify persistence.
  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });
  await reopened.press("id:nav-日历");
  await reopened.waitFor("id:calendar-day-2026-11-20 >> text:日历评审会议");
  await reopened.waitFor("id:calendar-day-2026-11-20 >> text:14:30");
  await reopened.waitFor("id:calendar-day-2026-11-22 >> text:截止 ");
  await reopened.waitFor("id:calendar-day-2026-11-22 >> text:提交季度报告");
});

test("Calendar: respects persisted week_start=sunday and calendar_range=week preferences on startup", async () => {
  const ctx = createIsolatedWorkspace("kanon-calendar-prefs");
  const app = await ctx.openApp("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });

  await app.waitFor("id:nav-设置");
  await app.press("id:nav-设置");
  await app.waitFor("label:默认日历视图");
  await app.press("label:默认日历视图");
  await app.press("text:周视图");
  await app.press("label:每周起始日");
  await app.press("text:周日");

  const reopened = await ctx.reopen("../App.tsx", {
    platform: "macos",
    clockTime: START_MS,
  });
  await reopened.press("id:nav-日历");
  await reopened.waitFor("id:calendar");
  // Week starting Sunday for 2026-11-20 (Fri) is 2026-11-15 — 2026-11-21.
  await reopened.waitFor("text:11月15日 — 11月21日");
  expect(reopened.texts("id:calendar-weekdays")[0]).toBe("周日周一周二周三周四周五周六");
});
