import {
  effect,
  type NotificationPermission,
  Notifications,
  resource,
  Scroll,
  type ScrollRef,
  signal,
  Text,
  View,
  windowSize,
} from "nsh";
import { Application } from "nsh/desktop";

import { DEFAULT_DIGEST_TIME } from "../desktop/reminders";
import { SHORTCUT_ROWS, shortcutLabelsForAction } from "../shell/keymap";
import {
  PREF_CALENDAR_RANGE,
  PREF_CARRYOVER,
  PREF_COMPLETION_SOUND,
  PREF_DAILY_DIGEST,
  PREF_DIGEST_TIME,
  PREF_DOCUMENT_WIDTH,
  PREF_DUE_REMINDER,
  PREF_OPEN_IN_NEW_TAB,
  PREF_OUTLINE,
  PREF_QUICK_NOTES_LAYOUT,
  PREF_START_PAGE,
  PREF_TIME_FORMAT,
  PREF_WEEK_START,
  PREF_WORD_COUNT,
  panelOpen,
  preference,
  type SettingsPage,
  setPreference,
  setSettingsPage,
  settingsPage,
} from "../store";
import { Button, type IconName, NavTab, NavTabs, revealMotion, Switch, TimeField } from "../ui";
import { AboutPage } from "./about";
import { AppearancePage } from "./appearance";
import {
  type ChoiceOption,
  ChoiceSelect,
  PreferenceRow,
  PreferenceSwitch,
  SettingsSubpageHeader,
} from "./controls";
import { DataPage } from "./data";

interface PageMeta {
  page: SettingsPage;
  title: string;
  icon: IconName;
  description: string;
}

const PAGES: readonly PageMeta[] = [
  {
    page: "general",
    title: "通用",
    icon: "settings",
    description: "配置启动行为、日历排期习惯与日常交互偏好。",
  },
  {
    page: "appearance",
    title: "外观",
    icon: "sun",
    description: "外观统一应用于窗口、侧栏和内容区。",
  },
  {
    page: "editor",
    title: "编辑与文档",
    icon: "document",
    description: "调整文档纸面和小记的默认布局。",
  },
  {
    page: "notifications",
    title: "通知与提醒",
    icon: "clock",
    description: "管理任务提醒和逾期结转提示。",
  },
  {
    page: "data",
    title: "数据与备份",
    icon: "local",
    description: "知识库、文档、项目、任务与小记均保存在本机。",
  },
  {
    page: "shortcuts",
    title: "快捷键",
    icon: "outline",
    description: "用键盘快速完成导航、切换与写作操作。",
  },
  {
    page: "about",
    title: "关于",
    icon: "brand",
    description: "把知识库、待办与项目收拢在一处安静的本地工作台。",
  },
];

const START_PAGE_OPTIONS: ChoiceOption[] = [
  { value: "today", title: "今天" },
  { value: "start", title: "开始" },
  { value: "tasks", title: "待办" },
  { value: "calendar", title: "日历" },
  { value: "notes", title: "小记" },
];

const CALENDAR_RANGE_OPTIONS: ChoiceOption[] = [
  { value: "month", title: "月视图" },
  { value: "week", title: "周视图" },
  { value: "three", title: "3 天视图" },
];

const WEEK_START_OPTIONS: ChoiceOption[] = [
  { value: "monday", title: "周一" },
  { value: "sunday", title: "周日" },
];

const TIME_FORMAT_OPTIONS: ChoiceOption[] = [
  { value: "24h", title: "24 小时制（14:00）" },
  { value: "12h", title: "12 小时制（下午 2:00）" },
];

const DOCUMENT_WIDTH_OPTIONS: ChoiceOption[] = [
  { value: "standard", title: "标准纸面" },
  { value: "wide", title: "宽屏画布" },
];

const NOTES_LAYOUT_OPTIONS: ChoiceOption[] = [
  { value: "stream", title: "时间流" },
  { value: "grid", title: "网格" },
];

const DUE_REMINDER_OPTIONS: ChoiceOption[] = [
  { value: "off", title: "关闭" },
  { value: "0m", title: "准时提醒" },
  { value: "15m", title: "提前 15 分钟" },
  { value: "30m", title: "提前 30 分钟" },
  { value: "60m", title: "提前 1 小时" },
];

function LaunchAtLoginControl() {
  const launchAtLogin = resource(async () => {
    try {
      return await Application.launchAtLogin();
    } catch {
      return false;
    }
  });
  const busy = signal(false);
  const notice = signal("");
  const enabled = (): boolean | null => launchAtLogin() ?? null;

  return (
    <View class="items-end gap-1">
      <Switch
        label="开机自动启动"
        checked={enabled() === true}
        disabled={busy() || enabled() === null}
        onChange={(next) => {
          const previous = enabled() ?? false;
          busy.set(true);
          notice.set("");
          launchAtLogin.mutate(next);
          void (async () => {
            try {
              await Application.setLaunchAtLogin(next);
              const actual = await Application.launchAtLogin();
              launchAtLogin.mutate(actual);
              if (actual !== next) {
                notice.set("请在系统的登录项设置中确认。");
              }
            } catch (err) {
              const raw = String(err);
              try {
                launchAtLogin.mutate(await Application.launchAtLogin());
              } catch {
                launchAtLogin.mutate(previous);
              }
              notice.set(
                raw.includes("UNAVAILABLE")
                  ? "当前运行方式不支持开机启动。"
                  : "未能更改。请检查系统的登录项设置。",
              );
            } finally {
              busy.set(false);
            }
          })();
        }}
      />
      <If when={notice().length > 0}>
        <Text role="status" class="text-sm text-fg-muted">
          {notice()}
        </Text>
      </If>
    </View>
  );
}

function GeneralPage(props: { onSaveError: (failed: boolean) => void }) {
  return (
    <View class="gap-3">
      <PreferenceRow
        title="启动页"
        description="重新打开 Kanon 时默认显示的页面。"
        control={
          <ChoiceSelect
            label="启动页"
            prefKey={PREF_START_PAGE}
            defaultValue="today"
            options={START_PAGE_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="默认日历视图"
        description="进入日历时默认显示的时间范围。"
        control={
          <ChoiceSelect
            label="默认日历视图"
            prefKey={PREF_CALENDAR_RANGE}
            defaultValue="month"
            options={CALENDAR_RANGE_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="每周起始日"
        description="同时应用于主日历与右侧迷你日历。"
        control={
          <ChoiceSelect
            label="每周起始日"
            prefKey={PREF_WEEK_START}
            defaultValue="monday"
            options={WEEK_START_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="时间格式"
        description="控制任务与日程中的时间显示格式。"
        control={
          <ChoiceSelect
            label="时间格式"
            prefKey={PREF_TIME_FORMAT}
            defaultValue="24h"
            options={TIME_FORMAT_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="侧栏项目与知识库在新标签打开"
        description="开启后会保留当前标签页，在新标签打开项目或知识库。"
        control={
          <PreferenceSwitch
            label="侧栏项目与知识库在新标签打开"
            prefKey={PREF_OPEN_IN_NEW_TAB}
            defaultChecked={false}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="任务完成音效"
        description="将任务标为完成时播放简短提示音。"
        control={
          <PreferenceSwitch
            label="任务完成音效"
            prefKey={PREF_COMPLETION_SOUND}
            defaultChecked={true}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="开机自动启动"
        description="登录系统后打开此 Kanon。系统审批状态以系统设置为准。"
        control={<LaunchAtLoginControl />}
      />
    </View>
  );
}

function EditorPage(props: { onSaveError: (failed: boolean) => void }) {
  return (
    <View class="gap-3">
      <PreferenceRow
        title="文档页面宽度"
        description="同时应用于文档的阅读和编辑界面。"
        control={
          <ChoiceSelect
            label="文档页面宽度"
            prefKey={PREF_DOCUMENT_WIDTH}
            defaultValue="standard"
            options={DOCUMENT_WIDTH_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="显示文档字数统计"
        description="在阅读纸面左下方显示正文字数。"
        control={
          <PreferenceSwitch
            label="显示文档字数统计"
            prefKey={PREF_WORD_COUNT}
            defaultChecked={true}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="阅读态悬浮大纲入口"
        description="收起右侧面板后，在阅读纸面旁显示大纲。"
        control={
          <PreferenceSwitch
            label="阅读态悬浮大纲入口"
            prefKey={PREF_OUTLINE}
            defaultChecked={true}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="小记默认布局"
        description="切换小记的时间流或网格排列。"
        control={
          <ChoiceSelect
            label="小记默认布局"
            prefKey={PREF_QUICK_NOTES_LAYOUT}
            defaultValue="stream"
            options={NOTES_LAYOUT_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
    </View>
  );
}

function NotificationsPage(props: { onSaveError: (failed: boolean) => void }) {
  const permission = resource(async (): Promise<NotificationPermission> => {
    try {
      return await Notifications.permission();
    } catch {
      return "unavailable";
    }
  });

  const permissionLabel = () => {
    switch (permission() ?? null) {
      case null:
        return "正在读取权限…";
      case "granted":
        return "已允许";
      case "denied":
        return "已关闭，请在系统设置中允许";
      case "default":
        return "尚未授权";
      default:
        return "当前运行环境不支持";
    }
  };

  const digestEnabled = () => preference(PREF_DAILY_DIGEST) === "true";
  const digestTime = () => preference(PREF_DIGEST_TIME) ?? DEFAULT_DIGEST_TIME;

  return (
    <View class="gap-3">
      <PreferenceRow
        title="系统通知"
        description="Kanon 打开时发送，关闭应用后不会在后台运行。"
        control={
          <View class="flex-row items-center gap-2">
            <Text class="text-sm text-fg-muted">{permissionLabel()}</Text>
            <If when={permission() === "default"}>
              <Button
                variant="soft"
                label="允许通知"
                onPress={() => {
                  void (async () => {
                    try {
                      permission.mutate(await Notifications.requestPermission());
                    } catch {
                      permission.mutate("unavailable");
                    }
                  })();
                }}
              />
            </If>
          </View>
        }
      />
      <PreferenceRow
        title="逾期任务结转提醒条"
        description="在「今天」展示之前未完成的排期任务。"
        control={
          <PreferenceSwitch
            label="逾期任务结转提醒条"
            prefKey={PREF_CARRYOVER}
            defaultChecked={true}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="每日晨间概览"
        description="在设定的时间汇总当日待办与项目里程碑。"
        control={
          <PreferenceSwitch
            label="每日晨间概览"
            prefKey={PREF_DAILY_DIGEST}
            defaultChecked={false}
            onSaveError={props.onSaveError}
          />
        }
      />
      <PreferenceRow
        title="晨间概览时间"
        description="按本地时间发送。"
        control={
          <TimeField
            label="晨间概览时间"
            value={digestTime()}
            disabled={!digestEnabled()}
            onChange={(next) => {
              try {
                setPreference(PREF_DIGEST_TIME, next);
                props.onSaveError(false);
              } catch {
                props.onSaveError(true);
              }
            }}
          />
        }
      />
      <PreferenceRow
        title="任务到期前提醒"
        description="只提醒设置了具体截止时间的未完成任务。"
        control={
          <ChoiceSelect
            label="任务到期前提醒"
            prefKey={PREF_DUE_REMINDER}
            defaultValue="off"
            options={DUE_REMINDER_OPTIONS}
            onSaveError={props.onSaveError}
          />
        }
      />
    </View>
  );
}

/** Shortcuts reference rendered directly from `SHORTCUT_ROWS` in `src/shell/keymap.ts`. */
function ShortcutsPage() {
  const rows = SHORTCUT_ROWS.map((row) => {
    const labels = [...new Set(row.actions.flatMap((action) => shortcutLabelsForAction(action)))];
    return { title: row.title, labels };
  });

  return (
    <View>
      <Each of={rows} key={(row) => row.title}>
        {(row) => (
          <View class="flex-row items-center justify-between gap-2 border-b border-border-subtle py-2">
            <Text class="text-sm text-fg-body">{row().title}</Text>
            <View class="flex-row flex-wrap justify-end gap-1">
              <Each of={row().labels} key={(label) => label}>
                {(label) => (
                  <Text class="rounded-(--radius-row) bg-control-bg px-2 py-1 text-xs text-fg-primary">
                    {label()}
                  </Text>
                )}
              </Each>
            </View>
          </View>
        )}
      </Each>
    </View>
  );
}

function ActiveSubpage(props: { page: SettingsPage; onSaveError: (failed: boolean) => void }) {
  const meta = () => PAGES.find((p) => p.page === props.page) ?? PAGES[0];
  const reveal = revealMotion();

  return (
    <View style={reveal.style} class="gap-3">
      <SettingsSubpageHeader title={meta().title} description={meta().description} />
      {(() => {
        switch (props.page) {
          case "general":
            return <GeneralPage onSaveError={props.onSaveError} />;
          case "appearance":
            return <AppearancePage onSaveError={props.onSaveError} />;
          case "editor":
            return <EditorPage onSaveError={props.onSaveError} />;
          case "notifications":
            return <NotificationsPage onSaveError={props.onSaveError} />;
          case "data":
            return <DataPage />;
          case "shortcuts":
            return <ShortcutsPage />;
          case "about":
            return <AboutPage />;
        }
      })()}
    </View>
  );
}

/** Complete TSX Settings workbench covering all 7 subpages with responsive tab layout. */
export function SettingsView() {
  const failed = signal(false);
  let scrollRef: ScrollRef | undefined;
  effect(() => {
    settingsPage();
    scrollRef?.scrollTo({ y: 0, animated: false });
  });
  const compact = () => {
    const width = windowSize().width;
    return width < 1024 || (width < 1280 && panelOpen());
  };

  return (
    <View class="mx-auto min-h-0 w-full max-w-[960px] flex-1 gap-4 p-5">
      <View class="gap-1">
        <Text role="header" class="text-3xl font-bold text-fg-primary">
          设置
        </Text>
        <Text class="text-sm text-fg-muted">自定义你的 Kanon 工作区</Text>
      </View>

      <View class={`min-h-0 flex-1 gap-6 ${compact() ? "flex-col items-stretch" : "flex-row"}`}>
        <NavTabs label="设置分类" compact={compact()}>
          <Each of={PAGES} key={(item) => item.page}>
            {(item) => (
              <NavTab
                icon={item().icon}
                label={item().title}
                selected={settingsPage() === item().page}
                onPress={() => {
                  failed.set(false);
                  setSettingsPage(item().page);
                }}
              />
            )}
          </Each>
        </NavTabs>

        <Scroll
          ref={(node) => {
            scrollRef = node;
          }}
          class="min-h-0 min-w-0 flex-1"
        >
          <View class="gap-3 px-1 pb-2">
            <ActiveSubpage page={settingsPage()} onSaveError={failed.set} />
            <If when={failed()}>
              <Text role="status" class="text-sm text-danger">
                无法保存设置。请检查工作区是否可写，然后重试。
              </Text>
            </If>
          </View>
        </Scroll>
      </View>
    </View>
  );
}
