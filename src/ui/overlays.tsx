import { platform, Text, View, type JSX, type ViewRef } from "nsh";
import {
  AlertDialog as BaseAlertDialog,
  Command as BaseCommand,
  ContextMenu as BaseContextMenu,
  Dialog as BaseDialog,
  Menu as BaseMenu,
  MenuItem as BaseMenuItem,
  MenuSeparator as BaseMenuSeparator,
  Popover as BasePopover,
  Sheet as BaseSheet,
  Submenu as BaseSubmenu,
  Tab as BaseTab,
  Tabs as BaseTabs,
  type AlertDialogOptions,
  type AlertDialogResult,
  type CommandItem,
  type OpenChangeReason,
} from "nsh/base";

import { Icon, type IconName } from "./icons";
import {
  dialogEnterMotion,
  DURATION_FAST_CLASS,
  DURATION_INSTANT_CLASS,
  modalAnimation,
  popupFadeOpacity,
  PRESS_SCALE_BUTTON,
  pressScale,
} from "./motion";

export type { AlertDialogOptions, AlertDialogResult, CommandItem, OpenChangeReason };

/** Shared popup surface chrome used across Popover, Menu, ContextMenu, and Select. */
export const POPUP_SURFACE_CLASS = `rounded-(--radius-card) border border-border-default bg-popover p-1 shadow-md transition-opacity ${DURATION_FAST_CLASS} ease-out`;

/** Shared menu row styling. */
export const MENU_ITEM_CLASS =
  "flex-row items-center gap-2 rounded-(--radius-row) px-3 py-2 hover:bg-control-hover focus:bg-control-hover active:bg-control-bg disabled:opacity-45";

export interface PopoverProps {
  open?: boolean | null;
  defaultOpen?: boolean;
  placement?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  offset?: number;
  closeOnEscape?: boolean;
  closeOnPressOutside?: boolean;
  anchor?: ViewRef | null;
  trigger: JSX.Element;
  popupClass?: string;
  testID?: string;
  onOpenChange?: (event: { open: boolean; reason: OpenChangeReason }) => void;
  onCancel?: () => void;
  children: JSX.Element;
}

/** Shared popover wrapper with consistent surface styling and reduced-motion fade. */
export function Popover(props: PopoverProps) {
  return (
    <BasePopover
      testID={props.testID}
      open={props.open}
      defaultOpen={props.defaultOpen}
      placement={props.placement ?? "bottom"}
      align={props.align ?? "center"}
      offset={props.offset ?? 4}
      closeOnEscape={props.closeOnEscape}
      closeOnPressOutside={props.closeOnPressOutside}
      anchor={props.anchor}
      trigger={props.trigger}
      popupClass={`${POPUP_SURFACE_CLASS} ${props.popupClass ?? ""}`}
      popupStartingStyle={{ opacity: popupFadeOpacity() }}
      popupEndingStyle={{ opacity: popupFadeOpacity() }}
      onOpenChange={props.onOpenChange}
      onCancel={props.onCancel}
    >
      {props.children}
    </BasePopover>
  );
}

export interface MenuProps {
  open?: boolean | null;
  defaultOpen?: boolean;
  placement?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  offset?: number;
  trigger: JSX.Element;
  popupClass?: string;
  testID?: string;
  onOpenChange?: (event: { open: boolean; reason: OpenChangeReason }) => void;
  children: JSX.Element;
}

/** Shared dropdown menu wrapper supporting cascading `Submenu` children. */
export function Menu(props: MenuProps) {
  return (
    <BaseMenu
      testID={props.testID}
      open={props.open}
      defaultOpen={props.defaultOpen}
      placement={props.placement ?? "bottom"}
      align={props.align ?? "start"}
      offset={props.offset ?? 4}
      trigger={props.trigger}
      popupClass={`${POPUP_SURFACE_CLASS} min-w-44 ${props.popupClass ?? ""}`}
      popupStartingStyle={{ opacity: popupFadeOpacity() }}
      popupEndingStyle={{ opacity: popupFadeOpacity() }}
      onOpenChange={props.onOpenChange}
    >
      {props.children}
    </BaseMenu>
  );
}

export interface ContextMenuProps {
  open?: boolean | null;
  disabled?: boolean;
  offset?: number;
  trigger: JSX.Element;
  popupClass?: string;
  testID?: string;
  onOpenChange?: (event: { open: boolean; reason: OpenChangeReason }) => void;
  children: JSX.Element;
}

/** Shared right-click context menu wrapper. */
export function ContextMenu(props: ContextMenuProps) {
  return (
    <BaseContextMenu
      testID={props.testID}
      open={props.open}
      disabled={props.disabled}
      offset={props.offset ?? 4}
      trigger={props.trigger}
      popupClass={`${POPUP_SURFACE_CLASS} min-w-44 ${props.popupClass ?? ""}`}
      popupStartingStyle={{ opacity: popupFadeOpacity() }}
      popupEndingStyle={{ opacity: popupFadeOpacity() }}
      onOpenChange={props.onOpenChange}
    >
      {props.children}
    </BaseContextMenu>
  );
}

export interface MenuItemProps {
  label?: string;
  icon?: IconName;
  danger?: boolean;
  checked?: boolean;
  disabled?: boolean;
  closeOnSelect?: boolean;
  testID?: string;
  onSelect?: () => void;
  children?: JSX.Element;
}

/** Styled menu item for `Menu`, `ContextMenu`, and `Submenu`. */
export function MenuItem(props: MenuItemProps) {
  return (
    <BaseMenuItem
      testID={props.testID}
      checked={props.checked}
      disabled={props.disabled}
      destructive={props.danger}
      closeOnSelect={props.closeOnSelect}
      onSelect={props.onSelect}
      class={MENU_ITEM_CLASS}
    >
      <If when={props.icon}>
        {(name) => (
          <Icon name={name()} size={14} color={props.danger ? "danger" : "fg-muted"} />
        )}
      </If>
      <If when={props.label}>
        {(label) => (
          <Text class={`text-sm ${props.danger ? "text-danger" : "text-fg-primary"}`}>
            {label()}
          </Text>
        )}
      </If>
      {props.children}
    </BaseMenuItem>
  );
}

/** Destructive menu item shortcut. */
export function MenuDangerItem(props: Omit<MenuItemProps, "danger">) {
  return <MenuItem {...props} danger={true} />;
}

/** Shared hairline separator between menu groups. */
export function MenuSeparator() {
  return <BaseMenuSeparator class="my-1 h-px bg-border-subtle" />;
}

export interface SubmenuProps {
  label: string;
  icon?: IconName;
  disabled?: boolean;
  offset?: number;
  children: JSX.Element;
}

/** Cascading submenu inside `Menu` or `ContextMenu` (never inline accordion). */
export function Submenu(props: SubmenuProps) {
  return (
    <BaseSubmenu
      disabled={props.disabled}
      offset={props.offset ?? 4}
      trigger={
        <View class={`${MENU_ITEM_CLASS} justify-between`}>
          <View class="flex-row items-center gap-2">
            <If when={props.icon}>
              {(name) => <Icon name={name()} size={14} color="fg-muted" />}
            </If>
            <Text class="text-sm text-fg-primary">{props.label}</Text>
          </View>
          <Icon name="right" size={13} color="fg-muted" />
        </View>
      }
      back={
        <View class={`${MENU_ITEM_CLASS}`}>
          <Icon name="left" size={13} color="fg-muted" />
          <Text class="text-sm text-fg-primary">{props.label}</Text>
        </View>
      }
    >
      {props.children}
    </BaseSubmenu>
  );
}

export interface DialogProps {
  open: boolean;
  title: string;
  description?: string;
  role?: "dialog" | "alertdialog";
  autoFocus?: boolean;
  closeOnEscape?: boolean;
  closeOnBackdropPress?: boolean;
  maxWidthClass?: string;
  testID?: string;
  onOpenChange?: (open: boolean) => void;
  onCancel?: () => void;
  footer?: JSX.Element;
  children: JSX.Element;
}

/** Shared modal dialog wrapping `nsh/base`'s `Dialog` with enter motion honoring reduced motion. */
export function Dialog(props: DialogProps) {
  const enter = dialogEnterMotion();
  return (
    <BaseDialog
      testID={props.testID}
      open={props.open}
      role={props.role ?? "dialog"}
      accessibilityLabel={props.title}
      accessibilityDescription={props.description}
      animation={modalAnimation()}
      autoFocus={props.autoFocus}
      closeOnEscape={props.closeOnEscape}
      closeOnBackdropPress={props.closeOnBackdropPress}
      onOpenChange={(e) => props.onOpenChange?.(e.open)}
      onCancel={props.onCancel}
      backdropClass={platform.desktop ? "bg-shell-bg/45" : "bg-shell-bg/60"}
      class={`m-auto w-full ${props.maxWidthClass ?? "max-w-[460px]"} gap-3 rounded-(--radius-panel) border border-border-default bg-panel-raised p-5 shadow-lg`}
      style={enter.style}
    >
      <View class="gap-1.5">
        <Text role="header" class="text-lg font-semibold text-fg-primary">
          {props.title}
        </Text>
        <If when={props.description}>
          {(desc) => <Text class="text-sm text-fg-muted">{desc()}</Text>}
        </If>
      </View>
      {props.children}
      <If when={props.footer}>
        {(footer) => <View class="flex-row justify-end gap-2 pt-1">{footer()}</View>}
      </If>
    </BaseDialog>
  );
}

/** Fixed-width modal dialog card with description (`max-w-[420px]`). */
export function DialogCard(props: Omit<DialogProps, "maxWidthClass">) {
  return <Dialog {...props} maxWidthClass="max-w-[420px]" />;
}

/** Opens the platform's native alert dialog through Kanon's `src/ui/` seam. */
export function showAlertDialog(options: AlertDialogOptions): Promise<AlertDialogResult> {
  return BaseAlertDialog.show(options);
}

/** Standard destructive/confirmation alert dialog helper. */
export async function confirmAction(params: {
  title: string;
  description?: string;
  confirmLabel: string;
  cancelLabel?: string;
  destructive?: boolean;
}): Promise<boolean> {
  const result = await BaseAlertDialog.show({
    title: params.title,
    description: params.description,
    actions: [
      { id: "cancel", label: params.cancelLabel ?? "取消", role: "cancel" },
      {
        id: "confirm",
        label: params.confirmLabel,
        role: params.destructive === false ? "default" : "destructive",
      },
    ],
  });
  return result.action === "confirm";
}

/** Re-exported module facade matching `nsh/base`'s `AlertDialog.show` contract. */
export const AlertDialog = {
  show: showAlertDialog,
};

export interface SheetProps {
  open: boolean;
  title: string;
  side?: "left" | "right" | "top" | "bottom";
  closeOnEscape?: boolean;
  closeOnBackdropPress?: boolean;
  popupClass?: string;
  testID?: string;
  footer?: JSX.Element;
  onOpenChange: (open: boolean) => void;
  children: JSX.Element;
}

/** Shared edge panel sheet wrapping `nsh/base`'s `Sheet`. */
export function Sheet(props: SheetProps) {
  return (
    <BaseSheet
      testID={props.testID}
      open={props.open}
      side={props.side ?? "right"}
      accessibilityLabel={props.title}
      closeOnEscape={props.closeOnEscape}
      closeOnBackdropPress={props.closeOnBackdropPress}
      onOpenChange={(e) => props.onOpenChange(e.open)}
      backdropClass="bg-shell-bg/35"
      popupClass={`border-border-subtle bg-panel-bg shadow-lg ${
        props.side === "bottom" || props.side === "top" ? "w-full" : "w-[320px] max-w-full"
      } ${props.popupClass ?? ""}`}
      footer={props.footer}
    >
      {props.children}
    </BaseSheet>
  );
}

export interface SearchDialogProps {
  open: boolean;
  items: CommandItem[];
  query?: string;
  placeholder?: string;
  emptyText?: string;
  testID?: string;
  onQueryChange: (query: string) => void;
  onSelect: (id: string) => void;
  onClose: () => void;
}

/** Global command palette dialog wrapping `nsh/base`'s `Dialog` + `Command`. */
export function SearchDialog(props: SearchDialogProps) {
  const enter = dialogEnterMotion();
  return (
    <BaseDialog
      testID={props.testID}
      open={props.open}
      role="dialog"
      accessibilityLabel="全局搜索"
      animation={modalAnimation()}
      closeOnEscape={false}
      onOpenChange={(e) => {
        if (!e.open) props.onClose();
      }}
      onCancel={props.onClose}
      backdropClass="bg-shell-bg/45"
      class="m-auto w-full max-w-[520px] rounded-(--radius-card) border border-border-default bg-popover p-3 shadow-lg"
      style={enter.style}
    >
      <BaseCommand
        items={props.items}
        query={props.query}
        filterable={false}
        autoFocus={true}
        accessibilityLabel="搜索结果"
        searchAccessibilityLabel="搜索工作区"
        placeholder={props.placeholder ?? "搜索工作区，或输入 > 查找命令"}
        onQueryChange={(e) => props.onQueryChange(e.query)}
        onSelect={(e) => props.onSelect(e.id)}
        onCancel={props.onClose}
        class="gap-2"
        searchClass="h-9 rounded-md bg-secondary px-3 text-sm text-foreground placeholder:text-muted-foreground"
        listClass="max-h-72"
        itemClass="rounded-md px-3 py-2 text-sm text-foreground focus:bg-secondary active:bg-secondary"
        groupClass="px-3 pt-2 text-xs text-muted-foreground"
        empty={<Text class="p-3 text-sm text-fg-muted">{props.emptyText ?? "未找到匹配结果"}</Text>}
      />
    </BaseDialog>
  );
}

/** Re-export styled `Command` for standalone command palettes. */
export function Command(props: {
  items: CommandItem[];
  query?: string;
  filterable?: boolean;
  autoFocus?: boolean;
  placeholder?: string;
  emptyText?: string;
  accessibilityLabel?: string;
  testID?: string;
  onQueryChange?: (query: string) => void;
  onSelect: (id: string) => void;
  onCancel?: () => void;
}) {
  return (
    <BaseCommand
      testID={props.testID}
      items={props.items}
      query={props.query}
      filterable={props.filterable ?? true}
      autoFocus={props.autoFocus}
      accessibilityLabel={props.accessibilityLabel ?? "命令列表"}
      searchAccessibilityLabel={props.accessibilityLabel ?? "搜索命令"}
      placeholder={props.placeholder ?? "输入关键词查找命令"}
      onQueryChange={props.onQueryChange ? (e) => props.onQueryChange!(e.query) : undefined}
      onSelect={(e) => props.onSelect(e.id)}
      onCancel={props.onCancel}
      class="gap-2"
      searchClass="h-9 rounded-md bg-secondary px-3 text-sm text-foreground placeholder:text-muted-foreground"
      listClass="max-h-72"
      itemClass="rounded-md px-3 py-2 text-sm text-foreground focus:bg-secondary active:bg-secondary"
      groupClass="px-3 pt-2 text-xs text-muted-foreground"
      empty={<Text class="p-3 text-sm text-fg-muted">{props.emptyText ?? "未找到匹配结果"}</Text>}
    />
  );
}

export type SegmentedKind = "track" | "pills";

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  accessibilityLabel?: string;
  icon?: IconName;
}

export interface SegmentedControlProps<T extends string> {
  label: string;
  kind?: SegmentedKind;
  equalWidth?: boolean;
  options: SegmentedOption<T>[];
  value: T;
  testID?: string;
  class?: string;
  onChange: (value: T) => void;
}

/** Shared segmented switcher built on `nsh/base`'s `Tabs` / `Tab`. */
export function SegmentedControl<T extends string>(props: SegmentedControlProps<T>) {
  const kind = (): SegmentedKind => props.kind ?? "track";
  return (
    <BaseTabs
      testID={props.testID}
      orientation="horizontal"
      accessibilityLabel={props.label}
      class={`flex-row items-center ${
        kind() === "track"
          ? "gap-0.5 rounded-(--radius-row) bg-control-bg p-0.75"
          : "flex-wrap gap-1"
      } ${props.class ?? ""}`}
      indicatorClass={
        kind() === "track"
          ? "top-0.75 bottom-0.75 rounded-(--radius) bg-panel-raised shadow-sm"
          : undefined
      }
    >
      <Each of={props.options} key={(opt) => opt.value}>
        {(opt) => {
          const isSelected = () => props.value === opt().value;
          return (
            <BaseTab
              selected={isSelected()}
              accessibilityLabel={opt().accessibilityLabel ?? opt().label}
              onPress={() => props.onChange(opt().value)}
              activeStyle={{ opacity: 0.85, scale: pressScale(PRESS_SCALE_BUTTON) }}
              class={`flex-row items-center justify-center gap-1 ${
                props.equalWidth ? "flex-1" : ""
              } ${
                kind() === "track"
                  ? "min-h-7 rounded-(--radius) px-3 py-0.5 hover:bg-control-hover/45"
                  : "min-h-6.5 rounded-full border px-2.5 py-0.5 border-border-default bg-transparent hover:bg-control-bg selected:border-accent selected:bg-accent-soft"
              } transition-all ${DURATION_FAST_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink`}
            >
              <If when={opt().icon}>
                {(glyph) => (
                  <Icon
                    name={glyph()}
                    size={14}
                    color={
                      isSelected()
                        ? kind() === "pills"
                          ? "accent-ink"
                          : "fg-primary"
                        : "fg-muted"
                    }
                  />
                )}
              </If>
              <Text
                class={`text-xs ${
                  isSelected()
                    ? kind() === "pills"
                      ? "text-accent-ink"
                      : "font-medium text-fg-primary"
                    : kind() === "pills"
                      ? "text-fg-body"
                      : "text-fg-muted"
                }`}
              >
                {opt().label}
              </Text>
            </BaseTab>
          );
        }}
      </Each>
    </BaseTabs>
  );
}

/** Vertical (or compact wrapping) navigation tab list built on `nsh/base`'s `Tabs`. */
export function NavTabs(props: {
  label: string;
  compact?: boolean;
  testID?: string;
  children: JSX.Element;
}) {
  return (
    <BaseTabs
      testID={props.testID}
      accessibilityLabel={props.label}
      class={props.compact ? "w-full flex-row flex-wrap gap-1" : "w-44 shrink-0 flex-col gap-1"}
    >
      {props.children}
    </BaseTabs>
  );
}

/** One navigation tab inside `NavTabs`. */
export function NavTab(props: {
  icon: IconName;
  label: string;
  selected: boolean;
  testID?: string;
  onPress: () => void;
}) {
  return (
    <BaseTab
      testID={props.testID}
      selected={props.selected}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.75, scale: pressScale(PRESS_SCALE_BUTTON) }}
      class={`min-h-8 flex-row items-center gap-2 rounded-(--radius-row) px-2 py-1 hover:bg-control-hover selected:bg-control-bg transition-all ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink`}
    >
      <Icon name={props.icon} size={15} color={props.selected ? "accent-ink" : "fg-body"} />
      <Text class={`text-sm ${props.selected ? "text-accent-ink font-medium" : "text-fg-body"}`}>
        {props.label}
      </Text>
    </BaseTab>
  );
}

/** Horizontal underline-indicator section tabs built on `nsh/base`'s `Tabs`. */
export function SectionTabs(props: { label: string; testID?: string; children: JSX.Element }) {
  return (
    <BaseTabs
      testID={props.testID}
      orientation="horizontal"
      accessibilityLabel={props.label}
      class="flex-row items-center gap-1 border-b border-border-subtle px-5 py-2"
      indicatorClass="bottom-0 h-0.5 bg-accent"
    >
      {props.children}
    </BaseTabs>
  );
}

/** One tab inside `SectionTabs`. */
export function SectionTab(props: {
  label: string;
  selected: boolean;
  testID?: string;
  onPress: () => void;
}) {
  return (
    <BaseTab
      testID={props.testID}
      selected={props.selected}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      activeStyle={{ opacity: 0.8, scale: pressScale(PRESS_SCALE_BUTTON) }}
      class={`min-h-8 items-center justify-center rounded-(--radius-row) px-3 py-1 hover:bg-control-hover transition-all ${DURATION_FAST_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink`}
    >
      <Text
        class={`text-sm ${
          props.selected ? "font-semibold text-fg-primary" : "text-fg-muted"
        }`}
      >
        {props.label}
      </Text>
    </BaseTab>
  );
}

export { BaseTabs as Tabs, BaseTab as Tab };
