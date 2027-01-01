import { type JSX, Text, View } from "nsh";

import { preference, setPreference } from "../store";
import { isCompact, SectionHeading, Select, type SelectItem, Switch } from "../ui";

/** Shared subtle rounded card section inside Settings subpages. */
export function SettingsCard(props: { testID?: string; class?: string; children: JSX.Element }) {
  return (
    <View
      testID={props.testID}
      class={`gap-2 rounded-(--radius-card) border border-border-subtle bg-panel-subtle p-4 ${
        props.class ?? ""
      }`}
    >
      {props.children}
    </View>
  );
}

/** Shared horizontal title + description + control row inside Settings subpages. */
export function PreferenceRow(props: { title: string; description: string; control: JSX.Element }) {
  return (
    <View
      class={`flex-row flex-wrap items-center justify-between gap-x-4 gap-y-2 border-b border-border-subtle ${
        isCompact() ? "py-2" : "py-3"
      }`}
    >
      <View class="min-w-41 flex-1 gap-1">
        <Text class="text-sm font-semibold text-fg-primary">{props.title}</Text>
        <Text class="text-xs text-fg-muted">{props.description}</Text>
      </View>
      <View class="max-w-full">{props.control}</View>
    </View>
  );
}

export interface ChoiceOption {
  value: string;
  title: string;
}

/** Preference-backed styled `Select` control. */
export function ChoiceSelect(props: {
  label: string;
  prefKey: string;
  defaultValue: string;
  options: readonly ChoiceOption[];
  onSaveError: (failed: boolean) => void;
}) {
  const items = (): SelectItem[] =>
    props.options.map((opt) => ({ value: opt.value, title: opt.title }));

  const currentValue = (): string => {
    const raw = preference(props.prefKey) ?? props.defaultValue;
    return props.options.some((opt) => opt.value === raw) ? raw : props.defaultValue;
  };

  return (
    <Select
      label={props.label}
      items={items()}
      value={currentValue()}
      align="end"
      cover={false}
      onChange={(next) => {
        if (!next) return;
        try {
          setPreference(props.prefKey, next);
          props.onSaveError(false);
        } catch {
          props.onSaveError(true);
        }
      }}
    />
  );
}

/** Preference-backed styled `Switch` control. */
export function PreferenceSwitch(props: {
  label: string;
  prefKey: string;
  defaultChecked: boolean;
  onSaveError: (failed: boolean) => void;
}) {
  const checked = (): boolean => {
    const raw = preference(props.prefKey);
    if (raw === null) return props.defaultChecked;
    return raw === "true";
  };

  return (
    <Switch
      label={props.label}
      checked={checked()}
      onChange={(next) => {
        try {
          setPreference(props.prefKey, next ? "true" : "false");
          props.onSaveError(false);
        } catch {
          props.onSaveError(true);
        }
      }}
    />
  );
}

/** Reusable header block for every Settings subpage. */
export function SettingsSubpageHeader(props: { title: string; description: string }) {
  return (
    <View class="gap-1">
      <SectionHeading label={props.title} />
      <Text class="text-sm text-fg-muted">{props.description}</Text>
    </View>
  );
}
