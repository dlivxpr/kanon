import { KanonRuntime } from "kanon-native";
import { colorScheme, Text, View } from "nsh";

import { PRIMARY_NAV } from "../shell/sidebar";
import {
  accentKey,
  appearanceMode,
  type ColorSchemeMode,
  PREF_DENSITY,
  PREF_TEXT_SIZE,
  PREF_UI_FONT,
  preference,
  routeTitle,
  setAccentKey,
  setAppearanceMode,
  setDensityKey,
  setTextSizeKey,
  setUiFontKey,
  uiFontKey,
} from "../store";
import {
  ACTIVE_SCALE_BUTTON_CLASS,
  BareButton,
  DURATION_INSTANT_CLASS,
  Icon,
  parseDensityMode,
  SectionHeading,
  Select,
  type SelectItem,
} from "../ui";
import { PreferenceRow, PreferenceSwitch } from "./controls";

const SYSTEM_ACCENT_KEY = "system";

const UI_FONT_OPTIONS: SelectItem[] = [
  { value: "system", title: "系统默认" },
  { value: "rounded", title: "圆润无衬线" },
  { value: "serif", title: "衬线阅读" },
];

const DENSITY_OPTIONS: SelectItem[] = [
  { value: "comfortable", title: "舒适" },
  { value: "compact", title: "紧凑" },
];

function ThemePreviewHalf(props: { dark: boolean }) {
  const matchesCurrent = () => props.dark === (colorScheme() === "dark");
  const outerBg = () => (matchesCurrent() ? "bg-shell-bg" : "bg-fg-body");
  const sideBg = () => (matchesCurrent() ? "bg-shell-surface" : "bg-fg-muted");
  const sideBorder = () => (matchesCurrent() ? "border-shell-border" : "border-fg-muted");
  const panelBg = () => (matchesCurrent() ? "bg-panel-bg" : "bg-fg-primary");
  const panelBorder = () => (matchesCurrent() ? "border-border-subtle" : "border-fg-muted");

  return (
    <View class={`flex-1 flex-row ${outerBg()}`}>
      <View class={`w-[30%] border-r ${sideBg()} ${sideBorder()}`} />
      <View class={`m-2 flex-1 rounded-(--radius-row) border ${panelBg()} ${panelBorder()}`} />
    </View>
  );
}

function ThemeOptionCard(props: {
  mode: ColorSchemeMode;
  label: string;
  onSaveError: (failed: boolean) => void;
}) {
  const isSelected = () => appearanceMode() === props.mode;
  const isDark = () => props.mode === "dark";
  const isSystem = () => props.mode === "system";

  return (
    <BareButton
      accessibilityLabel={props.label}
      selected={isSelected()}
      onPress={() => {
        try {
          setAppearanceMode(props.mode);
          props.onSaveError(false);
        } catch {
          props.onSaveError(true);
        }
      }}
      class={`min-w-0 flex-1 flex-col items-stretch gap-2 rounded-(--radius-card) border bg-panel-raised p-2 hover:bg-panel-subtle active:bg-control-hover transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink ${
        isSelected() ? "border-accent-ink" : "border-border-subtle"
      }`}
    >
      <View class="h-19 w-full flex-row overflow-hidden rounded-(--radius-row)">
        <ThemePreviewHalf dark={isDark()} />
        <If when={isSystem()}>
          <ThemePreviewHalf dark={true} />
        </If>
      </View>
      <Text class="text-sm text-fg-primary">{props.label}</Text>
    </BareButton>
  );
}

function AccentChoices(props: { onSaveError: (failed: boolean) => void }) {
  const presets = KanonRuntime.accentPresets();
  const isSystemSelected = () => accentKey() === SYSTEM_ACCENT_KEY;

  const choose = (key: string) => {
    try {
      setAccentKey(key);
      props.onSaveError(false);
    } catch {
      props.onSaveError(true);
    }
  };

  return (
    <View class="flex-row flex-wrap items-center gap-3">
      <Each of={presets} key={(preset) => preset.key}>
        {(preset) => {
          const isSelected = () => accentKey() === preset().key;
          return (
            <BareButton
              accessibilityLabel={preset().label}
              selected={isSelected()}
              onPress={() => choose(preset().key)}
              style={{ backgroundColor: preset().marker }}
              class={`size-6.5 items-center justify-center rounded-full border-2 hover:opacity-85 motion-safe:active:scale-[0.94] transition-all ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink ${
                isSelected() ? "border-accent-ink" : "border-transparent"
              }`}
            >
              <If when={isSelected()}>
                <Icon name="check" size={13} tint={preset().onMarker} />
              </If>
            </BareButton>
          );
        }}
      </Each>

      <BareButton
        testID="accent-system"
        accessibilityLabel="跟随系统强调色"
        selected={isSystemSelected()}
        onPress={() => choose(SYSTEM_ACCENT_KEY)}
        class={`min-h-6.5 flex-row items-center gap-1.5 rounded-full border-2 px-2.5 py-0.5 hover:bg-control-hover ${ACTIVE_SCALE_BUTTON_CLASS} transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink ${
          isSystemSelected()
            ? "border-accent-ink bg-accent-soft"
            : "border-border-default bg-control-bg"
        }`}
      >
        <View testID="accent-dot" class="size-3 rounded-full bg-accent" />
        <Text class={`text-xs ${isSystemSelected() ? "text-accent-ink" : "text-fg-body"}`}>
          跟随系统
        </Text>
        <If when={isSystemSelected()}>
          <Icon name="check" size={12} color="accent-ink" />
        </If>
      </BareButton>
    </View>
  );
}

/** Settings Appearance subpage controlling scheme, accent, text size, UI font, density, and sidebar nav visibility. */
export function AppearancePage(props: { onSaveError: (failed: boolean) => void }) {
  const rawTextSizes = KanonRuntime.textSizePresets();
  // Keep display order: small, standard, large, system (matching legacy Settings).
  const textSizeItems: SelectItem[] = ["small", "standard", "large", "system"]
    .map((key) => rawTextSizes.find((p) => p.key === key))
    .filter((p): p is NonNullable<typeof p> => Boolean(p))
    .map((p) => ({ value: p.key, title: p.label }));

  const activeTextSize = () => preference(PREF_TEXT_SIZE) ?? "standard";
  const activeUiFont = () => preference(PREF_UI_FONT) ?? uiFontKey();
  const activeDensity = () => parseDensityMode(preference(PREF_DENSITY));

  return (
    <View class="gap-3">
      <View class="flex-row gap-2">
        <ThemeOptionCard mode="light" label="浅色" onSaveError={props.onSaveError} />
        <ThemeOptionCard mode="dark" label="深色" onSaveError={props.onSaveError} />
        <ThemeOptionCard mode="system" label="跟随系统" onSaveError={props.onSaveError} />
      </View>

      <PreferenceRow
        title="主强调色"
        description="用于激活高亮、日期标记与主交互反馈。"
        control={<AccentChoices onSaveError={props.onSaveError} />}
      />

      <PreferenceRow
        title="文字大小"
        description="调整界面常用控件和文档文字的大小。"
        control={
          <Select
            label="文字大小"
            items={textSizeItems}
            value={activeTextSize()}
            align="end"
            cover={false}
            onChange={(next) => {
              if (!next) return;
              try {
                setTextSizeKey(next);
                props.onSaveError(false);
              } catch {
                props.onSaveError(true);
              }
            }}
          />
        }
      />

      <PreferenceRow
        title="界面字体"
        description="选择工作台和阅读纸面的字体风格。"
        control={
          <Select
            label="界面字体"
            items={UI_FONT_OPTIONS}
            value={activeUiFont()}
            align="end"
            cover={false}
            onChange={(next) => {
              if (!next) return;
              try {
                setUiFontKey(next);
                props.onSaveError(false);
              } catch {
                props.onSaveError(true);
              }
            }}
          />
        }
      />

      <PreferenceRow
        title="信息密度"
        description="紧凑模式减少列表与控件留白。"
        control={
          <Select
            label="信息密度"
            items={DENSITY_OPTIONS}
            value={activeDensity()}
            align="end"
            cover={false}
            onChange={(next) => {
              if (!next) return;
              try {
                setDensityKey(parseDensityMode(next));
                props.onSaveError(false);
              } catch {
                props.onSaveError(true);
              }
            }}
          />
        }
      />

      <SectionHeading label="侧栏主导航入口" class="pt-2" />
      <View>
        <Each of={PRIMARY_NAV} key={(entry) => entry.prefKey}>
          {(entry) => {
            const title = () => routeTitle(entry().route);
            const description = () =>
              entry().route.kind === "today"
                ? "日常聚焦入口，建议保持开启。"
                : "隐藏后仍可通过搜索与命令打开。";
            return (
              <PreferenceRow
                title={title()}
                description={description()}
                control={
                  <PreferenceSwitch
                    label={`显示${title()}`}
                    prefKey={entry().prefKey}
                    defaultChecked={true}
                    onSaveError={props.onSaveError}
                  />
                }
              />
            );
          }}
        </Each>
      </View>
    </View>
  );
}
