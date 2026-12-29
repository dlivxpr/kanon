import { expect, open, test } from "nsh/test";

test("global search command palette finds Tasks, navigates routes, and filters commands with >", async () => {
  const app = await open("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("id:context-pane");

  // Capture an Inbox Task from the right context panel and confirm Inbox badge updates.
  await app.type("text:速记待办，回车保存", "准备季度复盘");
  await app.press("id:context-pane >> role:button[添加任务]");
  await app.waitFor("label:收件箱 1 项任务");

  // Search for the Task in Command Palette and open its detail view.
  await app.press("label:全局搜索");
  await app.waitFor("role:dialog[全局搜索]");
  await app.type("label:搜索工作区", "季度复盘");
  await app.waitFor("text:准备季度复盘");
  await app.press("role:dialog[全局搜索] >> text:准备季度复盘");
  await app.waitFor("任务详情");

  // Leading ">" filters strictly to commands.
  await app.press("label:全局搜索");
  await app.waitFor("role:dialog[全局搜索]");
  await app.type("label:搜索工作区", "> 新建标签页");
  await app.waitFor("text:新建标签页");
  expect(app.shows("role:dialog[全局搜索] >> text:准备季度复盘")).toBe(false);
  await app.press("role:dialog[全局搜索] >> text:新建标签页");
  await app.waitFor("id:start-heading");
});
