import { expect, test } from "nsh/test";
import { createIsolatedWorkspace, floatingLocalTimeMs } from "./support/workspace.ts";

const PROBE_ENTRY = "./bridge.probe.tsx";

interface ProbeResult {
  name: string;
  ok: boolean;
  detail?: Record<string, unknown>;
  error?: string;
}

type ProbeApp = Awaited<ReturnType<ReturnType<typeof createIsolatedWorkspace>["openApp"]>>;

function readText(app: ProbeApp, selector: string): string {
  return app.texts(selector)[0] ?? "";
}

function readResults(app: ProbeApp): ProbeResult[] {
  const raw = readText(app, "id:probe-results") || "[]";
  return JSON.parse(raw) as ProbeResult[];
}

async function runStep(app: ProbeApp, stepName: string, buttonId: string): Promise<ProbeResult> {
  await app.press(`id:${buttonId}`);
  await app.waitUntil(() => readResults(app).some((r) => r.name === stepName), {
    timeout: 8000,
  });
  const entry = readResults(app).find((r) => r.name === stepName)!;
  if (!entry.ok) {
    throw new Error(`${stepName} failed: ${entry.error ?? "unknown"}`);
  }
  return entry;
}

test("bridge: lifecycle, HostClock, reactive signals, domain CRUD, async IO, editor coord, runtime, and restart persistence", async () => {
  const ctx = createIsolatedWorkspace("kanon-bridge-main");
  const startTime = floatingLocalTimeMs("2026-11-20 10:15");

  const app = await ctx.openApp(PROBE_ENTRY, {
    platform: "macos",
    clockTime: startTime,
  });

  const lifecycle = await runStep(app, "lifecycle", "btn-lifecycle");
  expect(lifecycle.detail?.defaultPath).toBe(ctx.dbPath);
  expect(lifecycle.detail?.clock).toBe("2026-11-20 10:15");

  await runStep(app, "domain_crud", "btn-crud");

  // Verify the Rust Signal -> JS Accessor updates JSX reactively on the next turn.
  await app.waitUntil(() => Number(readText(app, "id:live-rev") || "0") > 0, { timeout: 3000 });
  expect(readText(app, "id:live-clock")).toBe("2026-11-20 10:15");

  // Async blocking-offloaded backup, restore, export, and sanitized import round-trip.
  const asyncRes = await runStep(app, "async_ops", "btn-async");
  expect(asyncRes.detail?.backupValid).toBe(true);

  // Single-editor lock, IME composition guard, conflict resolution, named revision, flushAll.
  await runStep(app, "editor_coord", "btn-editor");
  await app.waitUntil(() => Number(readText(app, "id:live-editor-rev") || "0") > 0, {
    timeout: 3000,
  });

  // Advance the manual host clock and verify clockNow() updates reactively.
  await app.clock!.fastForward(15 * 60 * 1000);
  await app.press("id:btn-advance-clock");
  await app.waitUntil(() => readText(app, "id:live-clock") === "2026-11-20 10:30", {
    timeout: 3000,
  });

  // Runtime helpers (locale pin, color scheme, appearance presets, WCAG AA, WAV).
  await runStep(app, "runtime", "btn-runtime");

  // Release SQLite handle before reopening across a simulated restart.
  await app.press("id:btn-dispose");

  const restarted = await ctx.reopen(PROBE_ENTRY, {
    platform: "macos",
    clockTime: startTime,
  });
  await runStep(restarted, "restart", "btn-restart");
});
