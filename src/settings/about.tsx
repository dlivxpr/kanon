import { Clipboard, openUrl, signal, Text, View, type ClipboardWrite } from "nsh";

import { Button, DialogCard, Icon, SectionHeading } from "../ui";
import { PreferenceRow, SettingsCard } from "./controls";

// Matches `nsh.json` app metadata.
const APP_VERSION = "0.1.0";
const APP_BUILD = 1;
const APP_ID = "io.github.dlivxpr.kanon";
const RELEASES_URL = "https://github.com/dlivxpr/kanon/releases";

/** Settings About subpage with version info, changelog dialog, external releases link, and clipboard copy. */
export function AboutPage() {
  const versionLabel = `v${APP_VERSION} · Build ${APP_BUILD}`;
  const versionInfo = `Kanon ${versionLabel} · ${APP_ID}`;
  const notesTitle = `更新日志 · v${APP_VERSION}`;

  const notesOpen = signal(false);
  const copying = signal(false);
  const copyResult = signal<ClipboardWrite | null>(null);
  const releaseFailed = signal(false);

  const copyVersion = () => {
    if (copying()) return;
    copying.set(true);
    copyResult.set(null);
    void (async () => {
      try {
        const result = await Clipboard.writeText(versionInfo);
        copyResult.set(result);
      } catch {
        copyResult.set("failed");
      } finally {
        copying.set(false);
      }
    })();
  };

  const openReleases = () => {
    releaseFailed.set(false);
    void (async () => {
      try {
        const result = await openUrl(RELEASES_URL);
        if (!result.opened) releaseFailed.set(true);
      } catch {
        releaseFailed.set(true);
      }
    })();
  };

  return (
    <View class="gap-3">
      <SettingsCard class="flex-row items-center gap-3">
        <View class="size-12 shrink-0 items-center justify-center rounded-(--radius-card) bg-brand-bg">
          <Icon name="brand" size={28} color="brand-fg" />
        </View>
        <View class="flex-1 gap-1">
          <SectionHeading label="关于 Kanon" />
          <Text class="text-sm text-fg-muted">本地优先 · 知识库、项目与待办</Text>
        </View>
      </SettingsCard>

      <PreferenceRow
        title="软件更新"
        description="当前构建未配置自动更新，发布信息以项目发布页为准。"
        control={
          <View class="flex-row flex-wrap gap-2">
            <Button variant="soft" label="更新日志" onPress={() => notesOpen.set(true)} />
            <Button variant="soft" label="查看发布" onPress={openReleases} />
          </View>
        }
      />

      <If when={releaseFailed()}>
        <Text class="text-sm text-fg-muted">
          无法打开浏览器。请访问 github.com/dlivxpr/kanon/releases。
        </Text>
      </If>

      <SettingsCard>
        <View class="flex-row flex-wrap items-center justify-between gap-2">
          <SectionHeading label="版本与构建信息" />
          <Button
            variant="soft"
            label="复制版本信息"
            disabled={copying()}
            onPress={copyVersion}
          />
        </View>

        <View class="gap-1.5">
          <View class="flex-row flex-wrap justify-between gap-2">
            <Text class="text-sm text-fg-muted">当前版本</Text>
            <Text class="text-sm text-fg-primary tabular-nums">{versionLabel}</Text>
          </View>
          <View class="flex-row flex-wrap justify-between gap-2">
            <Text class="text-sm text-fg-muted">应用标识</Text>
            <Text class="text-sm text-fg-primary">{APP_ID}</Text>
          </View>
          <View class="flex-row flex-wrap justify-between gap-2">
            <Text class="text-sm text-fg-muted">数据模式</Text>
            <Text class="text-sm text-fg-primary">本地优先 · 离线存储</Text>
          </View>
        </View>

        <If when={copyResult() !== null}>
          <Text
            role="status"
            class={`text-sm ${
              copyResult() === "written"
                ? "text-positive"
                : copyResult() === "failed"
                  ? "text-danger"
                  : "text-fg-muted"
            }`}
          >
            {copyResult() === "written"
              ? "已复制版本信息"
              : copyResult() === "failed"
                ? "复制失败，请重试。"
                : "已请求复制，请检查剪贴板。"}
          </Text>
        </If>
      </SettingsCard>

      <If when={notesOpen()}>
        <DialogCard
          open={true}
          title={notesTitle}
          description="工作台交互动效、单一收件箱入口，以及重新整理的设置页。"
          onOpenChange={(open) => {
            if (!open) notesOpen.set(false);
          }}
          onCancel={() => notesOpen.set(false)}
          footer={
            <Button variant="soft" label="关闭" onPress={() => notesOpen.set(false)} />
          }
        >
          <View />
        </DialogCard>
      </If>
    </View>
  );
}
