// Focused end-to-end smoke tests driven through the NSH JS test runner
// (`nsh test App.test.tsx`). Comprehensive functional, persistence, and
// edge-case coverage lives in the Rust `Headless` suite (`tests/ui/`), which
// runs in-process with deterministic clocks and isolated SQLite workspaces.
import { expect, open, test } from "nsh/test";

const QUICK_ADD = "text:添加任务，回车保存到所选日期";

test("workbench smoke: Today quick-add, toggle, and tab navigation", async () => {
  const app = await open(".", { width: 1280, height: 800 });
  await app.waitFor("今天");
  await app.waitFor("id:date-strip");

  await app.type(QUICK_ADD, "买牛奶");
  await app.press("id:quick-add");
  await app.waitFor("买牛奶");
  await app.waitFor("任务详情", { timeout: 2000 });

  await app.press("完成 买牛奶 >> nth=0");
  await app.waitFor("已完成");
  await app.press("关闭任务详情");

  await app.press("新建标签页");
  await app.waitFor("id:start-heading");
  await app.press("id:nav-待办");
  await app.waitFor("标签页 待办");
  await app.press("后退");
  await app.waitFor("id:start-heading");
  await app.press("关闭标签页 >> nth=1");
  await app.waitFor("id:date-strip");
});

test("appearance, light/dark chrome, and compact drawers follow open options", async () => {
  const app = await open(".", {
    width: 1280,
    height: 800,
    colorScheme: "light",
    reducedMotion: true,
  });
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#eceee7ff");
  await app.waitFor("id:window-topbar >> label:标签页 今天");

  await app.press("id:nav-设置");
  await app.press("label:外观");
  await app.press("label:深色");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#11120fff");
  await app.press("label:跟随系统");
  expect(app.viewStyle("id:window-topbar")?.backgroundColor).toBe("#eceee7ff");
  await app.press("label:钴蓝");
  await app.press("id:nav-待办");
  await app.waitFor("label:新建任务");
  expect(app.viewStyle("label:新建任务")?.backgroundColor).toBe("#3b82f6ff");

  const compact = await open(".", { width: 660, height: 720, platform: "windows" });
  await compact.waitFor("label:切换侧栏");
  expect(compact.shows("id:nav-待办")).toBe(false);
  await compact.press("label:切换侧栏");
  await compact.waitFor("id:nav-待办");
  await compact.press("id:nav-待办");
  await compact.waitFor("label:标签页 待办");
  expect(compact.shows("id:nav-待办")).toBe(false);
});

// Exercises the NSH runner (`nsh test`) end-to-end mount and focused-input
// native Escape path under NSH 0.10.x on desktop macOS, complementing the
// in-process Rust `Headless` coverage in `tests/ui/dialogs.rs`.
test("quick create, tag rename, and quick note convert dismiss with Escape", async () => {
  const app = await open(".", { width: 1280, height: 800, platform: "macos" });
  await app.waitFor("label:快速新建");

  await app.press("label:快速新建");
  await app.press("label:新建任务");
  await app.waitFor("label:名称");
  await app.type("label:名称", "不会保存的任务");
  await app.keyboard.press("escape");
  await app.waitFor("label:名称", { state: "gone" });

  await app.press("id:nav-小记");
  await app.type("label:小记正文", "测试退出对话框");
  await app.type("label:小记标签", "原标签");
  await app.press("id:publish-note");
  await app.waitFor("text:#原标签");

  await app.press("label:小记操作 1");
  await app.press("text:转为知识库文档");
  await app.waitFor("role:dialog[转为知识库文档]");
  await app.keyboard.press("escape");
  await app.waitFor("role:dialog[转为知识库文档]", { state: "gone" });

  await app.press("id:nav-标签");
  await app.press("label:查看标签 原标签");
  await app.press("label:重命名标签");
  await app.waitFor("label:新名称");
  await app.type("label:新名称", "改名草稿");
  await app.keyboard.press("escape");
  await app.waitFor("label:新名称", { state: "gone" });
  await app.waitFor("label:查看标签 原标签");
});

test("fontScale open option preserves deterministic layout and viewStyle without clipping", async () => {
  const normal = await open(".", {
    width: 1280,
    height: 800,
    colorScheme: "light",
    reducedMotion: true,
    fontScale: 1.0,
  });
  await normal.waitFor("id:window-topbar");
  await normal.waitFor("id:date-strip");

  const normalTopbar = normal.layout("id:window-topbar");
  expect(normalTopbar).not.toBeNull();
  expect(normalTopbar!.hidden).toBe(false);
  expect(normalTopbar!.clipped).toBe(false);
  expect(normalTopbar!.height).toBeGreaterThan(0);

  const normalTitle = normal.layout("id:nav-今天 >> text:今天");
  expect(normalTitle).not.toBeNull();
  expect(normalTitle!.clipped).toBe(false);

  const scaled = await open(".", {
    width: 1280,
    height: 800,
    colorScheme: "light",
    reducedMotion: true,
    fontScale: 1.5,
  });
  await scaled.waitFor("id:window-topbar");
  await scaled.waitFor("id:date-strip");

  const scaledTopbar = scaled.layout("id:window-topbar");
  expect(scaledTopbar).not.toBeNull();
  expect(scaledTopbar!.hidden).toBe(false);
  expect(scaledTopbar!.clipped).toBe(false);
  expect(scaledTopbar!.height).toBe(normalTopbar!.height);

  const scaledTitle = scaled.layout("id:nav-今天 >> text:今天");
  expect(scaledTitle).not.toBeNull();
  expect(scaledTitle!.clipped).toBe(false);
  expect(scaledTitle!.height).toBeGreaterThanOrEqual(normalTitle!.height);
});
