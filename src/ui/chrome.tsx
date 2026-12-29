import {
  createAnimatedValue,
  keymap,
  reduceMotion,
  Text,
  View,
  type JSX,
} from "nsh";
import { Button as BaseButton, Checkbox as BaseCheckbox } from "nsh/base";

import { rowMinHeight } from "./density";
import { Icon, type IconName } from "./icons";
import {
  checkEnterMotion,
  DURATION_FAST_CLASS,
  DURATION_INSTANT_CLASS,
  PRESS_SCALE_CIRCLE,
  pressScale,
} from "./motion";

export interface TaskCircleProps {
  checked: boolean;
  label: string;
  disabled?: boolean;
  testID?: string;
  onToggle: () => void;
}

function CheckMark() {
  const enter = checkEnterMotion();
  return (
    <View style={enter.style}>
      <Icon name="check" size={12} color="positive-foreground" />
    </View>
  );
}

/** Task completion circle (`done <-> todo`) with spring pulse honoring reduced motion. */
export function TaskCircle(props: TaskCircleProps) {
  const pulse = createAnimatedValue(1);

  return (
    <BaseCheckbox
      testID={props.testID}
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      onChange={(e) => {
        if (e.checked && !reduceMotion()) {
          pulse.set(0.82);
          void pulse.spring(1, { stiffness: 260, damping: 14, mass: 1 });
        } else {
          pulse.set(1);
        }
        props.onToggle();
      }}
      style={{ scale: pulse }}
      activeStyle={{ opacity: 0.8, scale: pressScale(PRESS_SCALE_CIRCLE) }}
      class={`size-5 shrink-0 items-center justify-center rounded-full border-2 ${
        props.checked ? "border-positive bg-positive" : "border-border-default bg-transparent"
      } transition-all ${DURATION_FAST_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink disabled:opacity-45`}
      indicatorClass="size-4 items-center justify-center"
      indicator={
        <If when={props.checked}>
          <CheckMark />
        </If>
      }
    />
  );
}

/** Rounded workbench panel (main canvas, right context panel). */
export function Panel(props: { testID?: string; class?: string; children: JSX.Element }) {
  return (
    <View
      testID={props.testID}
      class={`min-h-0 min-w-0 flex-1 overflow-hidden rounded-(--radius-panel) border border-border-subtle bg-panel-bg ${
        props.class ?? ""
      }`}
    >
      {props.children}
    </View>
  );
}

/** Small semantic metadata chip (e.g. Task Tag). */
export function Chip(props: {
  label: string;
  tone?: "info" | "accent" | "warning" | "positive" | "danger" | "neutral";
  testID?: string;
  class?: string;
}) {
  const toneClass = () => {
    switch (props.tone ?? "info") {
      case "accent":
        return "bg-accent-soft text-accent-ink";
      case "warning":
        return "bg-warning-soft text-warning";
      case "positive":
        return "bg-positive-soft text-positive";
      case "danger":
        return "bg-danger-soft text-danger";
      case "neutral":
        return "bg-control-bg text-fg-body";
      default:
        return "bg-info-soft text-info";
    }
  };
  const bgClass = () => toneClass().split(" ")[0];
  const fgClass = () => toneClass().split(" ")[1];

  return (
    <View testID={props.testID} class={`rounded-md px-2 py-0.5 ${bgClass()} ${props.class ?? ""}`}>
      <Text class={`text-xs ${fgClass()}`}>{props.label}</Text>
    </View>
  );
}

/** Red overdue status badge (`逾期`). */
export function OverdueBadge(props: { testID?: string }) {
  return <Chip testID={props.testID} label="逾期" tone="accent" />;
}

/** Standard hoverable row inside grouped task lists (follows density). */
export function ListRow(props: { testID?: string; class?: string; children: JSX.Element }) {
  return (
    <View
      testID={props.testID}
      style={{ minHeight: rowMinHeight() }}
      class={`flex-row items-center gap-3 rounded-(--radius-row) px-3 py-2 hover:bg-control-bg transition-colors ${DURATION_INSTANT_CLASS} ease-out ${
        props.class ?? ""
      }`}
    >
      {props.children}
    </View>
  );
}

/** Section heading inside a panel (`今天`, `收件箱`). */
export function SectionHeading(props: { label: string; testID?: string; class?: string }) {
  return (
    <Text
      testID={props.testID}
      role="header"
      class={`text-xs font-semibold text-fg-muted ${props.class ?? ""}`}
    >
      {props.label}
    </Text>
  );
}

/** Centered empty state for lists and views with no items. */
export function EmptyState(props: { title: string; hint: string; testID?: string; class?: string }) {
  return (
    <View
      testID={props.testID}
      class={`flex-1 items-center justify-center gap-2 ${props.class ?? ""}`}
    >
      <Text class="text-base font-semibold text-fg-muted">{props.title}</Text>
      <Text class="text-sm text-fg-muted">{props.hint}</Text>
    </View>
  );
}

/** Subtle 1px horizontal divider using semantic subtle border token. */
export function Divider(props: { class?: string }) {
  return <View class={`h-px w-full bg-border-subtle ${props.class ?? ""}`} />;
}

/** Dismissible backdrop covering the area outside a narrow-window drawer. */
export function DrawerBackdrop(props: {
  label: string;
  scrim?: boolean;
  testID?: string;
  onPress: () => void;
}) {
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class={`flex-1 ${props.scrim ? "bg-shell-bg/35" : "bg-transparent"}`}
    />
  );
}

function EscapeGuard(props: { onEscape: () => void }) {
  keymap.bind("escape", () => props.onEscape());
  return <View class="absolute" />;
}

/** Responsive narrow-window drawer container with gated Escape stacking priority. */
export function DrawerShell(props: {
  escapeEnabled: boolean;
  onEscape: () => void;
  testID?: string;
  class?: string;
  children: JSX.Element;
}) {
  return (
    <View testID={props.testID} class={`absolute inset-0 flex-row ${props.class ?? ""}`}>
      <If when={props.escapeEnabled}>
        <EscapeGuard onEscape={props.onEscape} />
      </If>
      {props.children}
    </View>
  );
}

/** Compact floating capsule rendered under the pointer while dragging tabs, nodes, or cards. */
export function DragPreviewCapsule(props: { icon: IconName; label: string; testID?: string }) {
  return (
    <View
      testID={props.testID ?? "drag-preview-capsule"}
      class="min-h-7 max-w-[220px] flex-row items-center gap-1.5 rounded-full border border-border-default bg-panel-raised px-3 py-1 shadow-md"
    >
      <Icon name={props.icon} size={13} color="accent-ink" />
      <Text style={{ numberOfLines: 1 }} class="text-xs font-medium text-fg-primary">
        {props.label}
      </Text>
    </View>
  );
}
