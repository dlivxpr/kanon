import { type InputRef, type JSX, signal, split, Text, View, type ViewRef } from "nsh";
import {
  Button as BaseButton,
  type ButtonProps as BaseButtonProps,
  Checkbox as BaseCheckbox,
  type CheckboxProps as BaseCheckboxProps,
  DatePicker as BaseDatePicker,
  Input as BaseInput,
  type InputProps as BaseInputProps,
  Select as BaseSelect,
  Switch as BaseSwitch,
  TimeField as BaseTimeField,
  Tooltip as BaseTooltip,
  type CalendarEntry,
  type SelectEntry,
  type SelectItem,
} from "nsh/base";

import { controlMinHClass } from "./density";
import { Icon, type IconColorToken, type IconName } from "./icons";
import {
  ACTIVE_SCALE_BUTTON_CLASS,
  ACTIVE_SCALE_ICON_CLASS,
  DURATION_FAST_CLASS,
  DURATION_INSTANT_CLASS,
} from "./motion";

export type { SelectEntry, SelectItem };

/** Visual variants of Kanon's shared button. */
export type ButtonVariant = "primary" | "positive" | "soft" | "ghost" | "danger";

export type ButtonSize = "sm" | "md";

const BUTTON_BG_CLASS: Record<ButtonVariant, string> = {
  primary: "bg-accent hover:bg-accent/90 border-transparent",
  positive: "bg-positive hover:bg-positive/90 border-transparent",
  soft: "bg-control-bg hover:bg-control-hover border-transparent",
  ghost: "bg-transparent hover:bg-control-hover border-transparent",
  danger: "bg-danger hover:bg-danger/90 border-transparent",
};

const BUTTON_FG_CLASS: Record<ButtonVariant, string> = {
  primary: "text-primary-foreground",
  positive: "text-positive-foreground",
  soft: "text-fg-primary",
  ghost: "text-fg-primary",
  danger: "text-primary-foreground",
};

const BUTTON_ICON_COLOR: Record<ButtonVariant, IconColorToken> = {
  primary: "primary-foreground",
  positive: "positive-foreground",
  soft: "fg-primary",
  ghost: "fg-primary",
  danger: "primary-foreground",
};

export interface ButtonProps {
  variant?: ButtonVariant;
  size?: ButtonSize;
  label?: string;
  icon?: IconName;
  iconSize?: number;
  disabled?: boolean;
  selected?: boolean;
  busy?: boolean;
  expanded?: boolean | null;
  hasPopup?: boolean;
  accessibilityLabel?: string | null;
  accessibilityHint?: string | null;
  testID?: string;
  class?: string;
  tooltip?: JSX.Element;
  onPress?: () => void;
  children?: JSX.Element;
}

/** Shared Kanon button wrapping `nsh/base`'s `Button`. */
export function Button(props: ButtonProps) {
  const variant = (): ButtonVariant => props.variant ?? "soft";
  const size = (): ButtonSize => props.size ?? "md";
  const iconSize = () => props.iconSize ?? (size() === "sm" ? 13 : 14);
  const a11yLabel = () => props.accessibilityLabel ?? props.label ?? null;
  const fgClass = () =>
    variant() === "ghost" && props.selected ? "text-accent-ink" : BUTTON_FG_CLASS[variant()];
  const iconColor = (): IconColorToken =>
    variant() === "ghost" && props.selected ? "accent-ink" : BUTTON_ICON_COLOR[variant()];

  return (
    <BaseButton
      testID={props.testID}
      disabled={props.disabled}
      selected={props.selected}
      busy={props.busy}
      expanded={props.expanded}
      hasPopup={props.hasPopup}
      accessibilityLabel={a11yLabel()}
      accessibilityHint={props.accessibilityHint}
      tooltip={props.tooltip}
      onPress={props.onPress}
      class={`flex-row items-center justify-center gap-1.5 rounded-full border ${controlMinHClass()} ${
        size() === "sm" ? "px-3 py-0.5" : "px-4 py-1"
      } ${BUTTON_BG_CLASS[variant()]} ${
        variant() === "soft"
          ? "selected:border-accent-ink selected:bg-accent-soft"
          : variant() === "ghost"
            ? "selected:bg-accent-soft"
            : ""
      } active:opacity-85 ${ACTIVE_SCALE_BUTTON_CLASS} transition-all ${DURATION_FAST_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink disabled:opacity-50 ${
        props.class ?? ""
      }`}
    >
      <If when={props.icon}>
        {(name) => <Icon name={name()} size={iconSize()} color={iconColor()} />}
      </If>
      <If when={props.label}>
        {(text) => (
          <Text class={`${size() === "sm" ? "text-xs" : "text-sm"} font-medium ${fgClass()}`}>
            {text()}
          </Text>
        )}
      </If>
      {props.children}
    </BaseButton>
  );
}

/** Unstyled semantic button wrapper for custom rows, cards, cells, and disclosures. */
export function BareButton(props: BaseButtonProps) {
  return <BaseButton {...props} />;
}

export interface TooltipProps {
  label: string;
  placement?: "top" | "bottom" | "left" | "right";
  testID?: string;
}

/** Shared bottom tooltip hint; opts out of font scaling to keep fixed compact geometry. */
export function Hint(props: TooltipProps) {
  return (
    <BaseTooltip
      testID={props.testID}
      placement={props.placement ?? "bottom"}
      class="rounded-(--radius-row) border border-border-default bg-popover px-2 py-1 shadow-sm"
    >
      <Text allowFontScaling={false} class="text-xs text-popover-foreground">
        {props.label}
      </Text>
    </BaseTooltip>
  );
}

export { Hint as Tooltip };

export interface ChromeButtonProps {
  icon: IconName;
  label: string;
  compact?: boolean;
  disabled?: boolean;
  selected?: boolean;
  tone?: "default" | "warning" | "accent";
  expanded?: boolean | null;
  hasPopup?: boolean;
  testID?: string;
  class?: string;
  onPress?: () => void;
}

/** Window topbar/chrome icon button matching Kanon's chrome token contract. */
export function ChromeButton(props: ChromeButtonProps) {
  const isCompact = () => props.compact ?? false;
  const iconColor = (): IconColorToken =>
    props.tone === "warning"
      ? "warning"
      : props.tone === "accent" && props.selected
        ? "accent-ink"
        : props.selected
          ? "shell-fg"
          : "shell-muted";
  const selectedClass = () =>
    props.tone === "accent" ? "selected:bg-accent-soft" : "selected:bg-shell-surface-active";
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      selected={props.selected}
      expanded={props.expanded}
      hasPopup={props.hasPopup}
      tooltip={<Hint label={props.label} />}
      onPress={props.onPress}
      class={`shrink-0 items-center justify-center rounded-(--radius-row) ${
        isCompact() ? "size-5.5" : "size-8"
      } hover:bg-shell-surface active:bg-shell-surface-active ${ACTIVE_SCALE_ICON_CLASS} ${selectedClass()} transition-all ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink disabled:opacity-40 ${
        props.class ?? ""
      }`}
    >
      <Icon name={props.icon} size={isCompact() ? 13 : 16} color={iconColor()} />
    </BaseButton>
  );
}

export interface PanelIconButtonProps {
  icon: IconName;
  label: string;
  disabled?: boolean;
  selected?: boolean;
  tone?: "default" | "warning";
  expanded?: boolean | null;
  hasPopup?: boolean;
  testID?: string;
  class?: string;
  onPress?: () => void;
}

/** Quiet icon button for interior panels (hover wash + press scale). */
export function PanelIconButton(props: PanelIconButtonProps) {
  const iconColor = (): IconColorToken =>
    props.tone === "warning" ? "warning" : props.selected ? "fg-primary" : "fg-muted";
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      selected={props.selected}
      expanded={props.expanded}
      hasPopup={props.hasPopup}
      tooltip={<Hint label={props.label} />}
      onPress={props.onPress}
      class={`size-6.5 shrink-0 items-center justify-center rounded-(--radius) bg-transparent hover:bg-control-hover active:opacity-70 ${ACTIVE_SCALE_ICON_CLASS} selected:bg-control-bg transition-all ${DURATION_FAST_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink disabled:opacity-40 ${
        props.class ?? ""
      }`}
    >
      <Icon name={props.icon} size={14} color={iconColor()} />
    </BaseButton>
  );
}

export interface InputProps {
  value?: string;
  defaultValue?: string;
  placeholder?: string;
  accessibilityLabel?: string | null;
  accessibilityDescribedBy?: ViewRef | null;
  invalid?: boolean;
  multiline?: boolean;
  masked?: boolean;
  readonly?: boolean;
  autoCorrect?: boolean;
  spellCheck?: boolean;
  autoFocus?: boolean;
  maxLength?: number;
  keyboardType?: BaseInputProps["keyboardType"];
  returnKeyType?: BaseInputProps["returnKeyType"];
  submitBehavior?: BaseInputProps["submitBehavior"];
  testID?: string;
  class?: string;
  ref?: InputRef | ((node: InputRef) => void);
  onChange?: (event: { value: string }) => void;
  onSubmit?: (event: { text: string }) => void;
  onKeyPress?: BaseInputProps["onKeyPress"];
  onCompositionChange?: BaseInputProps["onCompositionChange"];
  onFocus?: () => void;
  onBlur?: () => void;
}

/** Shared Kanon text input wrapping `nsh/base`'s `Input`. */
export function Input(props: InputProps) {
  return (
    <BaseInput
      ref={props.ref}
      testID={props.testID}
      value={props.value}
      defaultValue={props.defaultValue}
      placeholder={props.placeholder}
      accessibilityLabel={props.accessibilityLabel ?? props.placeholder ?? undefined}
      accessibilityDescribedBy={props.accessibilityDescribedBy}
      accessibilityState={props.invalid ? { invalid: true } : undefined}
      multiline={props.multiline}
      masked={props.masked}
      readonly={props.readonly}
      autoCorrect={props.autoCorrect}
      spellCheck={props.spellCheck}
      autoFocus={props.autoFocus}
      maxLength={props.maxLength}
      keyboardType={props.keyboardType}
      returnKeyType={props.returnKeyType}
      submitBehavior={props.submitBehavior}
      onChange={props.onChange}
      onSubmit={props.onSubmit}
      onKeyPress={props.onKeyPress}
      onCompositionChange={props.onCompositionChange}
      onFocus={props.onFocus}
      onBlur={props.onBlur}
      class={`min-w-0 rounded-(--radius) border bg-control-bg px-3 py-1.5 text-sm text-fg-primary placeholder:text-fg-muted caret-accent-ink ${
        props.multiline ? "min-h-24" : controlMinHClass()
      } ${
        props.invalid
          ? "border-danger focus-visible:outline-2 focus-visible:outline-danger"
          : "border-transparent focus:border-accent focus-visible:outline-2 focus-visible:outline-accent-ink"
      } transition-colors ${DURATION_INSTANT_CLASS} ease-out ${props.class ?? ""}`}
    />
  );
}

/** Multiline prose input built on `Input`. */
export function Textarea(props: Omit<InputProps, "multiline">) {
  return <Input {...props} multiline={true} />;
}

/** Shared Enter-to-commit input field (call `commitComposition()` on paired button press). */
export function SubmitField(
  props: Omit<InputProps, "onSubmit"> & { onSubmit: (text: string) => void },
) {
  const [own, rest] = split(props, ["onSubmit", "ref"]);
  let internalRef: InputRef | undefined;
  const assignRef = (node: InputRef) => {
    internalRef = node;
    if (typeof own.ref === "function") {
      own.ref(node);
    }
  };
  return (
    <Input
      {...rest}
      ref={assignRef}
      onSubmit={(e) => {
        internalRef?.commitComposition?.();
        own.onSubmit(e.text);
      }}
    />
  );
}

export const DATE_CORRECTION = "日期无效，请输入实际存在的日期（YYYY-MM-DD）。";

/** Inline validation/save feedback shown beneath its owning field. */
export function FieldError(props: {
  message?: string | null;
  ref?: (node: ViewRef) => void;
  testID?: string;
}) {
  return (
    <If when={props.message}>
      {(msg) => (
        <Text ref={props.ref} testID={props.testID} role="status" class="text-xs text-danger">
          {msg()}
        </Text>
      )}
    </If>
  );
}

export interface FieldProps {
  label: string;
  value?: string;
  defaultValue?: string;
  placeholder?: string;
  error?: string | null;
  help?: string | null;
  multiline?: boolean;
  masked?: boolean;
  readonly?: boolean;
  autoCorrect?: boolean;
  spellCheck?: boolean;
  autoFocus?: boolean;
  maxLength?: number;
  keyboardType?: BaseInputProps["keyboardType"];
  returnKeyType?: BaseInputProps["returnKeyType"];
  submitBehavior?: BaseInputProps["submitBehavior"];
  testID?: string;
  class?: string;
  ref?: (node: InputRef) => void;
  onChange?: (value: string) => void;
  onSubmit?: (text: string) => void;
  onCompositionChange?: BaseInputProps["onCompositionChange"];
}

/** Accessible labeled form field wrapping `Input` with description/error binding. */
export function Field(props: FieldProps) {
  const messageRef = signal<ViewRef | null>(null);
  const message = () => props.error ?? props.help ?? null;
  return (
    <View class={`gap-1.5 ${props.class ?? ""}`}>
      <Text class="text-sm font-medium text-fg-primary">{props.label}</Text>
      <Input
        ref={props.ref}
        testID={props.testID}
        value={props.value}
        defaultValue={props.defaultValue}
        placeholder={props.placeholder}
        accessibilityLabel={props.label}
        accessibilityDescribedBy={message() ? messageRef() : null}
        invalid={Boolean(props.error)}
        multiline={props.multiline}
        masked={props.masked}
        readonly={props.readonly}
        autoCorrect={props.autoCorrect}
        spellCheck={props.spellCheck}
        autoFocus={props.autoFocus}
        maxLength={props.maxLength}
        keyboardType={props.keyboardType}
        returnKeyType={props.returnKeyType}
        submitBehavior={props.submitBehavior}
        onChange={props.onChange ? (e) => props.onChange!(e.value) : undefined}
        onSubmit={props.onSubmit ? (e) => props.onSubmit!(e.text) : undefined}
        onCompositionChange={props.onCompositionChange}
      />
      <If when={message()}>
        {(msg) => (
          <Text
            ref={(node) => messageRef.set(node)}
            role={props.error ? "status" : undefined}
            class={`text-xs ${props.error ? "text-danger" : "text-fg-muted"}`}
          >
            {msg()}
          </Text>
        )}
      </If>
    </View>
  );
}

export interface SwitchProps {
  label: string;
  checked: boolean;
  disabled?: boolean;
  testID?: string;
  class?: string;
  onChange: (checked: boolean) => void;
}

/** Styled preference switch matching Kanon's Settings control contract. */
export function Switch(props: SwitchProps) {
  return (
    <BaseSwitch
      testID={props.testID}
      accessibilityLabel={props.label}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.checked)}
      class={`${controlMinHClass()} min-w-9.5 justify-center rounded-full active:opacity-80 focus-visible:outline-2 focus-visible:outline-accent-ink disabled:opacity-55 ${
        props.class ?? ""
      }`}
      trackClass={`h-5 w-9.5 justify-center rounded-full border border-border-default bg-control-bg p-0.5 checked:border-accent-ink checked:bg-accent-ink transition-colors ${DURATION_INSTANT_CLASS} ease-out`}
      thumbClass={`size-3.5 rounded-full bg-fg-muted checked:translate-x-4.5 checked:bg-panel-raised transition-transform ${DURATION_FAST_CLASS} ease-out`}
    />
  );
}

export interface CheckboxProps {
  checked: boolean;
  disabled?: boolean;
  indeterminate?: boolean;
  label: string;
  testID?: string;
  class?: string;
  onChange: (checked: boolean) => void;
}

/** Square inline checkbox for Document Checklist Items and subtasks. */
export function InlineCheckbox(props: CheckboxProps) {
  return (
    <BaseCheckbox
      testID={props.testID}
      accessibilityLabel={props.label}
      checked={props.checked}
      indeterminate={props.indeterminate}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.checked)}
      class={`size-4 shrink-0 items-center justify-center rounded-sm border-2 ${
        props.checked ? "border-positive bg-positive" : "border-border-default bg-transparent"
      } transition-colors ${DURATION_FAST_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink disabled:opacity-50 ${
        props.class ?? ""
      }`}
      indicatorClass="size-3 items-center justify-center"
      indicator={
        <If when={props.checked}>
          <Icon name="check" size={10} color="positive-foreground" />
        </If>
      }
    />
  );
}

export type { BaseCheckboxProps };
export { InlineCheckbox as Checkbox };

export interface SelectProps {
  label: string;
  items: SelectItem[];
  value: string | null;
  placeholder?: string;
  disabled?: boolean;
  searchable?: boolean;
  searchPlaceholder?: string;
  cover?: boolean | null;
  placement?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  empty?: JSX.Element;
  renderItem?: (entry: SelectEntry) => JSX.Element;
  testID?: string;
  class?: string;
  triggerClass?: string;
  onChange: (value: string | null) => void;
  onOpenChange?: (event: { open: boolean }) => void;
}

/** Shared styled `Select` wrapping `nsh/base`'s `Select` with popup fade motion. */
export function Select(props: SelectProps) {
  const selectedLabel = () => {
    const match = props.items.find((item) => item.value === props.value);
    return match?.title ?? props.placeholder ?? "";
  };

  return (
    <BaseSelect
      testID={props.testID}
      accessibilityLabel={props.label}
      items={props.items}
      value={props.value}
      placeholder={props.placeholder}
      disabled={props.disabled}
      searchable={props.searchable}
      searchPlaceholder={props.searchPlaceholder}
      cover={props.cover}
      placement={props.placement ?? "bottom"}
      align={props.align ?? "start"}
      offset={4}
      empty={props.empty}
      onChange={(e) => props.onChange(e.value)}
      onOpenChange={props.onOpenChange ? (e) => props.onOpenChange!({ open: e.open }) : undefined}
      popupClass={`rounded-(--radius-card) border border-border-default bg-popover p-1 shadow-md transition-opacity ${DURATION_FAST_CLASS} ease-out ${
        props.class ?? ""
      }`}
      popupStartingStyle={{ opacity: 0 }}
      popupEndingStyle={{ opacity: 0 }}
      itemClass="rounded-md focus:bg-secondary selected:bg-secondary active:bg-accent-soft"
      renderItem={
        props.renderItem ??
        ((entry: SelectEntry) => (
          <Text class="px-3 py-2 text-sm text-fg-primary">{entry.title}</Text>
        ))
      }
      trigger={
        <View
          class={`${controlMinHClass()} flex-row items-center justify-between gap-2 rounded-(--radius-row) border border-border-default bg-panel-raised px-3 py-1 hover:bg-control-hover active:bg-control-bg transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink ${
            props.triggerClass ?? ""
          }`}
        >
          <Text
            style={{ numberOfLines: 1 }}
            class={`min-w-0 text-sm ${props.value ? "text-fg-primary" : "text-fg-muted"}`}
          >
            {selectedLabel()}
          </Text>
          <Icon name="down" size={14} color="fg-muted" />
        </View>
      }
    />
  );
}

export interface TimeFieldProps {
  label: string;
  value: string | null;
  disabled?: boolean;
  testID?: string;
  class?: string;
  onChange: (value: string) => void;
}

/** Styled 24-hour `HH:MM` segmented time field wrapping `nsh/base`'s `TimeField`. */
export function TimeField(props: TimeFieldProps) {
  return (
    <BaseTimeField
      testID={props.testID}
      accessibilityLabel={props.label}
      value={props.value}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.value)}
      class={`h-8 flex-row items-center rounded-(--radius-row) bg-control-bg px-2 disabled:opacity-55 ${
        props.class ?? ""
      }`}
      segmentClass="min-w-5 rounded-sm px-1 text-sm text-fg-primary tabular-nums focus:bg-accent-soft focus:text-accent-ink"
    />
  );
}

export interface DatePickerProps {
  label: string;
  value: string | null;
  placeholder?: string;
  defaultMonth?: string | null;
  firstDayOfWeek?: number;
  cleanable?: boolean;
  clearLabel?: string;
  disabled?: boolean;
  testID?: string;
  class?: string;
  onChange: (value: string | null) => void;
}

const WEEKDAY_SHORT_ZH = ["日", "一", "二", "三", "四", "五", "六"] as const;

function renderCalendarEntry(entry: CalendarEntry): JSX.Element {
  switch (entry.kind) {
    case "previous":
      return <Icon name="left" size={13} color="fg-muted" />;
    case "next":
      return <Icon name="right" size={13} color="fg-muted" />;
    case "monthToggle":
    case "month":
      return (
        <Text style={{ numberOfLines: 1 }} class="text-xs font-medium text-fg-primary">
          {`${entry.value}月`}
        </Text>
      );
    case "yearToggle":
    case "year":
      return (
        <Text style={{ numberOfLines: 1 }} class="text-xs font-medium text-fg-primary tabular-nums">
          {`${entry.value}年`}
        </Text>
      );
    case "weekday":
      return (
        <Text class="text-xs text-fg-muted">
          {WEEKDAY_SHORT_ZH[entry.value] ?? String(entry.value)}
        </Text>
      );
    case "day":
      return <Text class="text-xs tabular-nums">{String(entry.value)}</Text>;
  }
}

/** Styled single-date picker wrapping `nsh/base`'s `DatePicker` with semantic tokens. */
export function DatePicker(props: DatePickerProps) {
  return (
    <View class={`flex-row items-center gap-1 ${props.class ?? ""}`}>
      <BaseDatePicker
        testID={props.testID}
        accessibilityLabel={props.label}
        value={props.value}
        defaultMonth={props.defaultMonth}
        firstDayOfWeek={props.firstDayOfWeek ?? 1}
        cleanable={props.cleanable}
        clearButtonAccessibilityLabel={props.clearLabel ?? `清除${props.label}`}
        disabled={props.disabled}
        placement="bottom"
        align="start"
        offset={4}
        onChange={(e) => {
          const next = e.value;
          if (typeof next === "string") {
            props.onChange(next);
          } else {
            props.onChange(null);
          }
        }}
        popupClass={`rounded-(--radius-card) border border-border-default bg-popover p-2 shadow-md transition-opacity ${DURATION_FAST_CLASS} ease-out`}
        popupStartingStyle={{ opacity: 0 }}
        popupEndingStyle={{ opacity: 0 }}
        contentClass="flex-col gap-2"
        calendarClass="gap-1.5"
        headerClass="flex-row items-center justify-between gap-1 px-1 pb-1"
        bodyClass="gap-1"
        monthClass="gap-1"
        rowClass="flex-row items-center gap-0.5"
        itemClass="min-w-8 h-8 px-1.5 items-center justify-center rounded-(--radius-row) text-xs text-fg-primary tabular-nums hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink data-outside:text-fg-muted data-today:border data-today:border-accent-ink selected:bg-accent-soft selected:text-accent-ink selected:font-semibold disabled:opacity-40"
        timeClass="flex-row items-center justify-between border-t border-border-subtle pt-2"
        timeFieldClass="h-8 flex-row items-center rounded-(--radius-row) bg-control-bg px-2"
        segmentClass="min-w-5 rounded-sm px-1 text-sm text-fg-primary tabular-nums focus:bg-accent-soft focus:text-accent-ink"
        separatorClass="text-sm text-fg-muted"
        clearButtonClass="size-6.5 shrink-0 items-center justify-center rounded-(--radius) bg-transparent hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
        clearButton={<Icon name="close" size={12} color="fg-muted" />}
        previousAccessibilityLabel="上一月"
        nextAccessibilityLabel="下一月"
        renderItem={renderCalendarEntry}
        trigger={
          <View
            class={`${controlMinHClass()} min-w-0 flex-1 flex-row items-center justify-between gap-2 rounded-(--radius-row) border border-border-default bg-control-bg px-2.5 py-1 hover:bg-control-hover active:bg-control-bg transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink`}
          >
            <Text
              style={{ numberOfLines: 1 }}
              class={`min-w-0 flex-1 text-sm tabular-nums ${
                props.value ? "text-fg-primary" : "text-fg-muted"
              }`}
            >
              {props.value ?? props.placeholder ?? "选择日期"}
            </Text>
            <Icon name="calendar" size={13} color="fg-muted" />
          </View>
        }
      />
    </View>
  );
}

/** Selectable rounded pill chip built on `BareButton`. */
export function OptionChip(props: {
  label: string;
  selected: boolean;
  accessibilityLabel?: string;
  testID?: string;
  onPress: () => void;
}) {
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel ?? `选择 ${props.label}`}
      selected={props.selected}
      onPress={props.onPress}
      class={`min-h-6.5 items-center justify-center rounded-full border px-2.5 py-0.5 hover:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink ${
        props.selected ? "border-accent bg-accent-soft" : "border-border-default bg-transparent"
      }`}
    >
      <Text class={`text-xs ${props.selected ? "text-accent-ink" : "text-fg-body"}`}>
        {props.label}
      </Text>
    </BaseButton>
  );
}

/** Standard clickable list/panel action row wrapping `BareButton`. */
export function ActionRow(props: {
  label: string;
  icon?: IconName;
  selected?: boolean;
  accessibilityLabel?: string;
  testID?: string;
  class?: string;
  onPress: () => void;
  children?: JSX.Element;
}) {
  return (
    <BaseButton
      testID={props.testID}
      selected={props.selected}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      onPress={props.onPress}
      class={`w-full min-w-0 flex-row items-center justify-start gap-2 rounded-(--radius-row) px-2 py-1.5 hover:bg-control-hover active:bg-control-bg selected:bg-accent-soft focus-visible:outline-2 focus-visible:outline-accent-ink ${
        props.class ?? ""
      }`}
    >
      <If when={props.icon}>
        {(name) => (
          <Icon name={name()} size={14} color={props.selected ? "accent-ink" : "fg-muted"} />
        )}
      </If>
      <Text
        style={{ numberOfLines: 1 }}
        class={`min-w-0 flex-1 text-sm ${
          props.selected ? "font-medium text-accent-ink" : "text-fg-primary"
        }`}
      >
        {props.label}
      </Text>
      {props.children}
    </BaseButton>
  );
}
