import { expect, open, test } from "nsh/test";

// Uses an isolated in-memory workspace harness so local `--target macos|windows`
// runs never touch the default app data directory even without `KANON_WORKSPACE_PATH`.
test("confirmed input survives leaving and returning to a composing Document", async () => {
  const app = await open("./tests/editor-composition.harness.tsx", { width: 1280, height: 800 });
  const quickCreate = "label:快速新建";
  const body = "label:文档正文";
  const documentTab = "label:标签页 输入法验收文档";
  const newTab = "label:新建标签页";
  const start = "id:start-heading";
  const confirmedText = "确认正文";
  await app.waitFor(quickCreate);
  await app.press(quickCreate);
  await app.press("role:dialog[快速新建] >> role:button[新建知识库]");
  await app.type("label:名称", "输入法验收手册");
  await app.press("text:创建");
  await app.waitFor("label:标签页 输入法验收手册");

  await app.press(quickCreate);
  await app.press("role:dialog[快速新建] >> role:button[新建文档]");
  await app.type("label:名称", "输入法验收文档");
  await app.press("text:创建");
  await app.waitFor(body);
  await app.compose(body, confirmedText);
  await app.waitFor("请先确认输入法文字");
  expect(app.enabled("完成")).toBe(false);
  await app.press(newTab);
  if (!app.shows(start)) {
    // The editor stays open when the native input has not confirmed the text.
    await app.waitFor(body);
    await app.waitFor("请先确认输入法文字");
    await app.compose(body, "");
    await app.type(body, confirmedText);
    await app.press(newTab);
    await app.waitFor(start);
  }
  // AppKit can confirm marked text when a pointer press takes focus away.
  // Either path should return to the same confirmed text exactly once.
  await app.press(documentTab);
  await app.waitFor(confirmedText);

  // The remounted body owns keyboard focus before any input is selected by the test.
  await app.keyboard.press("a");
  const confirmed = "text:/^(a确认正文|确认正文a)$/";
  await app.waitFor(confirmed);

  await app.press("完成");
  await app.waitFor("收藏文档");
  await app.waitFor(confirmed);
});
