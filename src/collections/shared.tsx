import { Text, View, type JSX } from "nsh";

import { BareButton, DURATION_INSTANT_CLASS, Icon, type IconName } from "../ui";

export interface CollectionRowProps {
  icon: IconName;
  title: string;
  kindLabel: string;
  openLabel: string;
  onPress: () => void;
  onMiddleClick?: () => void;
  trailing?: JSX.Element;
}

/**
 * Shared bucket row chrome (`.listline`) used inside virtualized `<List>`
 * cells on Favorites and Tags views. Reads all props inside bindings so cell
 * recycling never freezes stale item data.
 */
export function CollectionRow(props: CollectionRowProps) {
  return (
    <View class="mx-auto w-full max-w-[860px]">
      <View class="min-h-10 flex-row items-center gap-3 border-b border-border-subtle py-2.25">
        <View
          class="min-w-0 flex-1"
          onAuxClick={
            props.onMiddleClick
              ? (e) => {
                  if (e.button === "middle") props.onMiddleClick!();
                }
              : undefined
          }
        >
          <BareButton
            accessibilityLabel={props.openLabel}
            onPress={props.onPress}
            class={`min-w-0 flex-row items-center justify-start gap-2 rounded-(--radius-row) px-1 py-0.5 hover:bg-control-hover active:bg-control-bg transition-colors ${DURATION_INSTANT_CLASS} ease-out focus-visible:outline-2 focus-visible:outline-accent-ink`}
          >
            <Icon name={props.icon} size={16} color="fg-muted" />
            <Text
              style={{ numberOfLines: 1 }}
              class="min-w-0 flex-1 text-sm text-fg-primary"
            >
              {props.title}
            </Text>
          </BareButton>
        </View>
        <Text class="shrink-0 text-[11px] text-fg-muted">{props.kindLabel}</Text>
        {props.trailing}
      </View>
    </View>
  );
}
