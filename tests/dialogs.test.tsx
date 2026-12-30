import { expect, test } from "nsh/test";
import path from "path";

import { openKanon, tempRootDir } from "./support/workspace.ts";

test("quick-create dialog dismisses with Escape while input is focused", async () => {
  const app = await openKanon("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("label:快速新建");

  await app.press("label:快速新建");
  await app.press("label:新建任务");
  await app.waitFor("label:名称");
  await app.type("label:名称", "不会保存的任务");
  await app.keyboard.press("escape");
  await app.waitFor("label:名称", { state: "gone" });
  expect(app.shows("不会保存的任务")).toBe(false);
});

test("command palette Escape clears non-empty query first, then closes on second Escape", async () => {
  const app = await openKanon("../App.tsx", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("label:全局搜索");

  await app.press("label:全局搜索");
  await app.waitFor("role:dialog[全局搜索]");
  await app.type("label:搜索工作区", "设置");
  await app.waitFor("role:dialog[全局搜索] >> text:设置");

  // First Escape clears the query and keeps palette open.
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[全局搜索]");
  // Second Escape closes the palette.
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[全局搜索]", { state: "gone" });
});

test("localized error panels render cleanly for ForeignDatabase, UnknownWorkspace, and NewerWorkspace", async () => {
  const cases = [
    {
      path: path.join(tempRootDir(), "kanon-missing-foreign.sqlite3"),
      error: "[ForeignDatabase] other app",
      expected: "此数据库属于其他应用。请选择 Kanon 工作区文件。",
    },
    {
      path: path.join(tempRootDir(), "kanon-missing-unknown.sqlite3"),
      error: "[UnknownWorkspace] unrecognized",
      expected: "无法识别此文件的工作区格式。请选择 Kanon 工作区文件。",
    },
    {
      path: path.join(tempRootDir(), "kanon-missing-newer.sqlite3"),
      error: "[NewerWorkspace:99] too new",
      expected: "此工作区需要更新版本的 Kanon（文件格式 99）。请更新 Kanon 后重试。",
    },
  ];

  for (const item of cases) {
    const app = await openKanon("../App.tsx", {
      width: 1280,
      height: 800,
      workspacePath: item.path,
      modules: {
        "kanon-native": {
          "KanonWorkspace.open": () => {
            throw new Error(item.error);
          },
        },
      },
    });
    await app.waitFor("id:workspace-error-panel");
    expect(app.texts("id:workspace-error-panel").join(" ")).toContain(item.expected);
  }
});
