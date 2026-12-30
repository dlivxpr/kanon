import { expect, test } from "nsh/test";
import { openKanon } from "./support/workspace.ts";

test("global search command palette finds Tasks, navigates routes, and filters commands with >", async () => {
  const app = await openKanon("../App.tsx", { width: 1280, height: 800, platform: "macos" });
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

  // Close Task Detail so the right context panel returns to Overview for quick note capture.
  await app.press("label:关闭任务详情");
  await app.waitFor("id:context-pane >> text:速记小记");

  // Seed Knowledge Base, Document, Project, and Quick Note with a shared keyword.
  const keyword = "蓝图";

  // Quick Note
  await app.press("id:context-pane >> text:速记小记");
  await app.type("id:quick-capture-note", `小记${keyword}笔记`);
  await app.press("id:context-pane >> role:button[保存小记]");

  // Knowledge Base
  await app.press("label:快速新建");
  await app.waitFor("role:dialog[快速新建]");
  await app.press("role:dialog[快速新建] >> label:新建知识库");
  await app.waitFor("role:dialog[新建知识库]");
  await app.type("label:名称", `知识库${keyword}册`);
  await app.press("role:dialog[新建知识库] >> role:button[创建]");
  await app.waitFor(`label:标签页 知识库${keyword}册`);

  // Document
  await app.press("label:快速新建");
  await app.waitFor("role:dialog[快速新建]");
  await app.press("role:dialog[快速新建] >> label:新建文档");
  await app.waitFor("role:dialog[新建文档]");
  await app.type("label:名称", `文档${keyword}页`);
  await app.press("role:dialog[新建文档] >> role:button[创建]");
  await app.waitFor(`label:标签页 文档${keyword}页`);

  // Project
  await app.press("label:快速新建");
  await app.waitFor("role:dialog[快速新建]");
  await app.press("role:dialog[快速新建] >> label:新建项目");
  await app.waitFor("role:header[新建项目]");
  await app.type("label:项目名称", `项目${keyword}集`);
  await app.press("id:project-save");
  await app.waitFor(`label:标签页 项目${keyword}集`);

  // Global search hits across Document, Knowledge Base, Project, and Quick Note.
  await app.press("label:全局搜索");
  await app.waitFor("role:dialog[全局搜索]");
  await app.type("label:搜索工作区", keyword);
  await app.waitFor(`role:dialog[全局搜索] >> text:文档${keyword}页`);
  await app.waitFor(`role:dialog[全局搜索] >> text:知识库${keyword}册`);
  await app.waitFor(`role:dialog[全局搜索] >> text:项目${keyword}集`);
  await app.waitFor(`role:dialog[全局搜索] >> text:小记${keyword}笔记`);
});
