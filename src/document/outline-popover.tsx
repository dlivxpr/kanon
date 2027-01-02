import type { DocumentHeadingDto } from "kanon-native";
import { signal, Text, View } from "nsh";

import { BareButton, PanelIconButton, Popover } from "../ui";

/** Pure fallback outline extractor matching `DocumentCanvas` heading ordering. */
export function extractMarkdownOutline(markdown: string, maxLevel = 3): DocumentHeadingDto[] {
  const entries: DocumentHeadingDto[] = [];
  let inFence = false;
  let ordinal = 0;
  for (const rawLine of markdown.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
      inFence = !inFence;
      continue;
    }
    if (inFence) continue;
    const match = /^(#{1,6})\s+(.*)$/.exec(trimmed);
    if (!match) continue;
    const level = match[1].length;
    const title = match[2].replace(/\s+#+\s*$/, "").trim();
    if (title && level <= maxLevel) {
      entries.push({ level, text: title, ordinal });
    }
    ordinal += 1;
  }
  return entries;
}

/**
 * Reading-mode floating outline rail using a semantic `Popover`.
 * Shown on the paper's right edge while the right context panel is closed.
 */
export function OutlinePopover(props: {
  headings: DocumentHeadingDto[];
  onJump: (ordinal: number) => void;
}) {
  const open = signal(false);
  const ticks = () => props.headings.slice(0, 16);

  return (
    <View class="w-6 shrink-0 flex-col items-center gap-2 pt-6">
      <Popover
        testID="document-outline-popover"
        open={open()}
        onOpenChange={(e) => open.set(e.open)}
        placement="left"
        align="start"
        offset={4}
        popupClass="w-[220px] flex-col gap-1 p-2"
        trigger={
          <If
            when={props.headings.length > 0}
            else={
              <PanelIconButton
                testID="document-outline-trigger"
                icon="outline"
                label="文档大纲"
                selected={open()}
                hasPopup={true}
                expanded={open()}
              />
            }
          >
            <BareButton
              testID="document-outline-trigger"
              accessibilityLabel="文档大纲"
              selected={open()}
              hasPopup={true}
              expanded={open()}
              class="w-6 flex-col items-end justify-center gap-1.5 rounded-(--radius-row) py-2 pr-1 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
            >
              <Each of={ticks()} key={(item) => item.ordinal}>
                {(item) => (
                  <View
                    class={`h-0.5 rounded-full transition-colors ${
                      item().level === 1 ? "w-4" : item().level === 2 ? "w-3" : "w-2"
                    } ${open() ? "bg-accent-ink" : "bg-fg-muted opacity-60"}`}
                  />
                )}
              </Each>
            </BareButton>
          </If>
        }
      >
        <If
          when={props.headings.length > 0}
          else={<Text class="px-2 py-1 text-xs text-fg-muted">添加标题后会显示大纲。</Text>}
        >
          <View testID="document-outline-menu" class="flex-col gap-1">
            <Each of={props.headings} key={(item) => item.ordinal}>
              {(item) => (
                <BareButton
                  accessibilityLabel={item().text}
                  onPress={() => {
                    const ordinal = item().ordinal;
                    open.set(false);
                    props.onJump(ordinal);
                  }}
                  class="w-full flex-row items-center justify-start rounded-(--radius-row) px-2 py-1 hover:bg-control-hover focus-visible:outline-2 focus-visible:outline-accent-ink"
                >
                  <Text
                    style={{
                      marginLeft: Math.max(0, item().level - 1) * 10,
                      numberOfLines: 1,
                    }}
                    class="min-w-0 flex-1 text-xs text-fg-body"
                  >
                    {item().text}
                  </Text>
                </BareButton>
              )}
            </Each>
          </View>
        </If>
      </Popover>
    </View>
  );
}
