// Focused end-to-end smoke tests driven through the NSH JS test runner
// (`nsh test App.test.tsx`). Comprehensive coverage lives in co-located
// `src/**/*.test.ts` unit tests, modular `tests/*.test.tsx` suites, and
// Rust domain/bridge tests under `ext/kanon-native/tests/`.
import { expect, test } from "nsh/test";

import { openKanon } from "./tests/support/workspace.ts";

const QUICK_ADD = "text:添加任务，回车保存到所选日期";

test("workbench smoke: Today quick-add, toggle, tab navigation, and compact drawer", async () => {
  const app = await openKanon("./App.tsx", { width: 1280, height: 800 });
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

  const compact = await openKanon("./App.tsx", { width: 660, height: 720, platform: "windows" });
  await compact.waitFor("label:切换侧栏");
  expect(compact.shows("id:nav-待办")).toBe(false);
  await compact.press("label:切换侧栏");
  await compact.waitFor("id:nav-待办");
  await compact.press("id:nav-待办");
  await compact.waitFor("label:标签页 待办");
  expect(compact.shows("id:nav-待办")).toBe(false);
});

test("fontScale open option preserves deterministic layout and viewStyle without clipping", async () => {
  const normal = await openKanon("./App.tsx", {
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

  const scaled = await openKanon("./App.tsx", {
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
