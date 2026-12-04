import { expect, open, test } from "nsh/test";

// Run in a private workspace with `nsh test EditorComposition.test.tsx --target macos`.
test("confirmed input survives leaving and returning to a composing Document", async () => {
  const app = await open(".", { width: 1280, height: 800 });
  const quickCreate = "label:快速新建";
  const body = "label:文档正文";
  const documentTab = "label:标签页 输入法验收文档";
  await app.waitFor(quickCreate);
  await app.press(quickCreate);
  await app.press("label:新建知识库");
  await app.type("label:名称", "输入法验收手册");
  await app.press("text:创建");
  await app.waitFor("label:标签页 输入法验收手册");

  await app.press(quickCreate);
  await app.press("label:新建文档");
  await app.type("label:名称", "输入法验收文档");
  await app.press("text:创建");
  await app.waitFor(body);
  await app.compose(body, "weiqueren");
  await app.waitFor("请先确认输入法文字");
  expect(app.enabled("完成")).toBe(false);
  await app.press("label:新建标签页");
  expect(app.shows(body)).toBe(true);
  expect(app.shows("id:start-heading")).toBe(false);

  await app.compose(body, "");
  await app.type(body, "已确认");
  // The key goes to the currently focused input without selecting a field.
  await app.keyboard.press("a");
  await app.press("label:新建标签页");
  await app.waitFor("id:start-heading");
  await app.press(documentTab);
  await app.waitFor("已确认a");

  // The remounted body owns keyboard focus before any input is selected by the test.
  await app.keyboard.press("b");
  const confirmed = "text:/^(b已确认a|已确认ab)$/";
  await app.waitFor(confirmed);

  await app.press("完成");
  await app.waitFor("收藏文档");
  await app.waitFor(confirmed);
});
