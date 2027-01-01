import type { CatalogEntryDto, KnowledgeBaseDto, ProjectBindingDto } from "kanon-native";
import { computed, linkedSignal, Scroll, Text, View } from "nsh";

import {
  liveKnowledgeBases,
  openOrFocus,
  requireWorkspace,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import {
  BareButton,
  Button,
  Input,
  SectionHeading,
  SegmentedControl,
  type SegmentedOption,
  Select,
  type SelectEntry,
  type SelectItem,
} from "../ui";
import { groupingCatalogEntries, PROJECT_COLORS, PROJECT_EMOJIS } from "./helpers";

type BindMode = "none" | "wholeBook" | "node" | "newBook";

const BIND_MODE_OPTIONS: SegmentedOption<BindMode>[] = [
  { value: "none", label: "暂不关联" },
  { value: "wholeBook", label: "关联整本知识库" },
  { value: "node", label: "关联目录分组" },
  { value: "newBook", label: "新建同名知识库" },
];

function ColorPicker(props: { selected: () => string; onSelect: (value: string) => void }) {
  return (
    <View class="flex-col gap-1">
      <SectionHeading label="颜色" />
      <View class="flex-row gap-2">
        <Each of={PROJECT_COLORS} key={(item) => item.value}>
          {(item) => {
            const active = () => props.selected() === item().value;
            return (
              <BareButton
                accessibilityLabel={item().name}
                selected={active()}
                onPress={() => props.onSelect(item().value)}
                class={`size-6.5 items-center justify-center rounded-(--radius-row) border hover:bg-control-hover active:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink ${
                  active() ? "border-accent bg-accent-soft" : "border-border-subtle bg-transparent"
                }`}
              >
                <View style={{ backgroundColor: item().value }} class="size-4 rounded-full" />
              </BareButton>
            );
          }}
        </Each>
      </View>
    </View>
  );
}

function EmojiPicker(props: { selected: () => string; onSelect: (value: string) => void }) {
  return (
    <View class="flex-col gap-1">
      <SectionHeading label="图标" />
      <View class="flex-row gap-2">
        <Each of={PROJECT_EMOJIS} key={(item) => item}>
          {(item) => {
            const active = () => props.selected() === item();
            return (
              <BareButton
                accessibilityLabel={item()}
                selected={active()}
                onPress={() => props.onSelect(item())}
                class={`size-6.5 items-center justify-center rounded-(--radius-row) border hover:bg-control-hover active:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink ${
                  active() ? "border-accent bg-accent-soft" : "border-border-subtle bg-transparent"
                }`}
              >
                <Text class="text-sm">{item()}</Text>
              </BareButton>
            );
          }}
        </Each>
      </View>
    </View>
  );
}

function BookPicker(props: { bookId: () => number | null; onPickBook: (bookId: number) => void }) {
  const books = computed<KnowledgeBaseDto[]>(() => liveKnowledgeBases());
  const items = computed<SelectItem[]>(() =>
    books().map((kb) => ({ value: String(kb.id), title: kb.name })),
  );

  return (
    <Select
      testID="project-book-picker"
      label="选择知识库"
      placeholder="选择知识库"
      items={items()}
      value={props.bookId() === null ? null : String(props.bookId())}
      class="w-[240px]"
      triggerClass="w-[240px]"
      empty={<Text class="px-3 py-2 text-xs text-fg-muted">还没有知识库</Text>}
      onChange={(next) => {
        if (next !== null) props.onPickBook(Number(next));
      }}
    />
  );
}

function NodePicker(props: {
  bookId: () => number | null;
  nodeId: () => number | null;
  onPickNode: (nodeId: number) => void;
}) {
  const nodes = computed<CatalogEntryDto[]>(() => {
    const id = props.bookId();
    if (id === null) return [];
    workspaceRevision();
    const outline = workspaceInstance()?.catalogOutline(id) ?? [];
    return groupingCatalogEntries(outline);
  });

  const items = computed<SelectItem[]>(() =>
    nodes().map((entry) => ({ value: String(entry.node.id), title: entry.node.title })),
  );

  const depthById = computed<Map<string, number>>(() => {
    const map = new Map<string, number>();
    for (const entry of nodes()) {
      map.set(String(entry.node.id), entry.depth);
    }
    return map;
  });

  return (
    <Select
      testID="project-node-picker"
      label="选择目录分组"
      placeholder="选择目录分组"
      items={items()}
      value={props.nodeId() === null ? null : String(props.nodeId())}
      class="w-[240px]"
      triggerClass="w-[240px]"
      empty={<Text class="px-3 py-2 text-xs text-fg-muted">这本知识库还没有目录分组</Text>}
      renderItem={(entry: SelectEntry) => (
        <View
          style={{ paddingLeft: (depthById().get(entry.value) ?? 0) * 12 }}
          class="flex-row items-center"
        >
          <Text class="px-3 py-2 text-sm text-fg-primary">{entry.title}</Text>
        </View>
      )}
      onChange={(next) => {
        if (next !== null) props.onPickNode(Number(next));
      }}
    />
  );
}

/**
 * Full-page Project creator and editor following ADR-0001 binding rules
 * (`none` / whole Knowledge Base / grouping Catalog Node / new same-named KB).
 */
export function ProjectEditorView(props: { editingId: number | null }) {
  const existing = computed(() => {
    const id = props.editingId;
    if (id === null) return null;
    workspaceRevision();
    return workspaceInstance()?.project(id) ?? null;
  });

  const name = linkedSignal(() => existing()?.name ?? "");
  const description = linkedSignal(() => existing()?.description ?? "");
  const color = linkedSignal(() => existing()?.color ?? PROJECT_COLORS[0].value);
  const emoji = linkedSignal(() => existing()?.emoji ?? PROJECT_EMOJIS[0]);
  const mode = linkedSignal<BindMode>(() => {
    const proj = existing();
    if (!proj) return "none";
    if (proj.linkedGroupNodeId !== null) return "node";
    if (proj.linkedBookId !== null) return "wholeBook";
    return "none";
  });
  const bookSel = linkedSignal<number | null>(() => existing()?.linkedBookId ?? null);
  const nodeSel = linkedSignal<number | null>(() => existing()?.linkedGroupNodeId ?? null);

  const canSave = computed(() => {
    if (name().trim().length === 0) return false;
    if (mode() === "wholeBook" && bookSel() === null) return false;
    if (mode() === "node" && nodeSel() === null) return false;
    return true;
  });

  const submit = () => {
    if (!canSave()) return;
    const ws = requireWorkspace();
    const trimmedName = name().trim();
    const desc = description();
    const selectedColor = color();
    const selectedEmoji = emoji();
    const currentMode = mode();
    const selectedBook = bookSel();
    const selectedNode = nodeSel();

    let binding: ProjectBindingDto;
    if (currentMode === "none") {
      binding = { kind: "none" };
    } else if (currentMode === "wholeBook") {
      if (selectedBook === null) return;
      binding = { kind: "book", bookId: selectedBook };
    } else if (currentMode === "node") {
      if (selectedNode === null) return;
      binding = { kind: "node", nodeId: selectedNode };
    } else {
      binding = { kind: "newBook" };
    }

    const editingId = props.editingId;
    if (editingId !== null) {
      if (currentMode === "newBook") {
        ws.updateProject(editingId, {
          name: trimmedName,
          description: desc,
          color: selectedColor,
          emoji: selectedEmoji,
        });
        ws.bindNewBook(editingId);
      } else {
        const linkedBookId =
          binding.kind === "book"
            ? binding.bookId
            : binding.kind === "node"
              ? (ws.catalogNode(binding.nodeId)?.bookId ?? null)
              : null;
        const linkedGroupNodeId = binding.kind === "node" ? binding.nodeId : null;
        ws.updateProject(editingId, {
          name: trimmedName,
          description: desc,
          color: selectedColor,
          emoji: selectedEmoji,
          linkedBookId:
            linkedBookId !== null ? { op: "set", value: linkedBookId } : { op: "clear" },
          linkedGroupNodeId:
            linkedGroupNodeId !== null ? { op: "set", value: linkedGroupNodeId } : { op: "clear" },
        });
      }
      openOrFocus({ kind: "project", id: editingId });
      return;
    }

    const created = ws.createProjectWithBinding(trimmedName, selectedColor, selectedEmoji, binding);
    if (desc.length > 0) {
      ws.updateProject(created.id, { description: desc });
    }
    openOrFocus({ kind: "project", id: created.id });
  };

  const cancel = () => {
    if (props.editingId !== null) {
      openOrFocus({ kind: "project", id: props.editingId });
    } else {
      openOrFocus({ kind: "tasks" });
    }
  };

  return (
    <View class="min-h-0 flex-1 flex-col">
      <Scroll class="min-h-0 flex-1">
        <View class="mx-auto w-full max-w-[640px] flex-col gap-4 p-5">
          <Text role="header" class="text-xl font-bold text-fg-primary">
            {props.editingId !== null ? "编辑项目" : "新建项目"}
          </Text>

          <View class="flex-col gap-1">
            <SectionHeading label="名称" />
            <Input
              placeholder="项目名称"
              accessibilityLabel="项目名称"
              value={name()}
              onChange={(e) => name.set(e.value)}
            />
          </View>

          <View class="flex-col gap-1">
            <SectionHeading label="简介" />
            <Input
              placeholder="这个项目要达成什么？"
              accessibilityLabel="项目简介"
              value={description()}
              onChange={(e) => description.set(e.value)}
            />
          </View>

          <View class="flex-row flex-wrap gap-4">
            <ColorPicker selected={color} onSelect={(v) => color.set(v)} />
            <EmojiPicker selected={emoji} onSelect={(v) => emoji.set(v)} />
          </View>

          <View class="flex-col gap-2">
            <SectionHeading label="关联文档来源（ADR-0001）" />
            <SegmentedControl
              testID="project-bind-mode"
              label="关联文档来源"
              kind="pills"
              options={BIND_MODE_OPTIONS}
              value={mode()}
              onChange={(next) => mode.set(next)}
            />

            <If when={mode() === "wholeBook" || mode() === "node"}>
              <BookPicker
                bookId={bookSel}
                onPickBook={(nextBook) => {
                  if (bookSel() !== nextBook) {
                    nodeSel.set(null);
                    bookSel.set(nextBook);
                  }
                }}
              />
            </If>

            <If when={mode() === "node"}>
              <NodePicker
                bookId={bookSel}
                nodeId={nodeSel}
                onPickNode={(nextNode) => nodeSel.set(nextNode)}
              />
            </If>

            <If when={mode() === "newBook"}>
              <Text class="text-xs text-fg-muted">
                创建项目时同时新建一本同名知识库，项目的文档默认落在它的目录顶部。
              </Text>
            </If>
          </View>

          <View class="flex-row gap-2">
            <Button
              testID="project-save"
              variant="primary"
              label={props.editingId !== null ? "保存" : "创建项目"}
              disabled={!canSave()}
              onPress={submit}
            />
            <Button variant="ghost" label="取消" onPress={cancel} />
          </View>
        </View>
      </Scroll>
    </View>
  );
}
