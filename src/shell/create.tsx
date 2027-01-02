import { type DocumentTemplateDto, KanonRuntime } from "kanon-native";
import { batch, computed, type InputRef, linkedSignal, signal, Text, View } from "nsh";

import {
  activeTab,
  closeCreate,
  createMode,
  liveKnowledgeBases,
  openCreate,
  openOrFocus,
  requireWorkspace,
  setTabEditingDocument,
  workspaceInstance,
  workspaceRevision,
} from "../store";
import { BareButton, Button, Dialog, Field, Icon, PanelIconButton, Select } from "../ui";
import { openTaskDetail } from "./task-row";

const pendingTemplateSignal = signal<DocumentTemplateDto | null>(null);

export function openDocumentCreateWithTemplate(template: DocumentTemplateDto): void {
  pendingTemplateSignal.set(template);
  openCreate("document");
}

function CreateChoice(props: {
  icon: "tasks" | "project" | "books" | "document" | "note";
  label: string;
  accessibilityLabel?: string;
  onPress: () => void;
}) {
  return (
    <BareButton
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      onPress={props.onPress}
      class="min-h-9 flex-row items-center justify-start gap-2 rounded-(--radius-row) px-2 py-1.5 hover:bg-control-hover active:bg-control-bg focus-visible:outline-2 focus-visible:outline-accent-ink"
    >
      <Icon name={props.icon} size={16} color="info" />
      <Text style={{ numberOfLines: 1 }} class="text-sm text-fg-primary">
        {props.label}
      </Text>
    </BareButton>
  );
}

function CreationForm(props: { mode: "task" | "book" | "document" }) {
  const books = computed(() => liveKnowledgeBases());
  const activeTemplate = computed(() =>
    props.mode === "document" ? pendingTemplateSignal() : null,
  );
  const draft = linkedSignal<string>(() => activeTemplate()?.title ?? "");
  const selectedBookId = linkedSignal<number | null>(() => books()[0]?.id ?? null);
  const failed = signal(false);
  let nameRef: InputRef | undefined;

  const submit = () => {
    const trimmed = draft().trim();
    if (!trimmed) return;
    const ws = requireWorkspace();
    try {
      if (props.mode === "task") {
        const created = ws.createTask({ title: trimmed });
        openTaskDetail(created.task.id);
      } else if (props.mode === "book") {
        const created = ws.createKnowledgeBase(trimmed);
        openOrFocus({ kind: "book", id: created.id });
      } else {
        const bookId = selectedBookId();
        if (bookId === null) return;
        const body = activeTemplate()?.markdown ?? "";
        const doc = ws.createDocumentWithBody(bookId, null, trimmed, body);
        pendingTemplateSignal.set(null);
        batch(() => {
          openOrFocus({ kind: "document", id: doc.id });
          setTabEditingDocument(activeTab().id, doc.id);
        });
      }
      closeCreate();
    } catch {
      failed.set(true);
    }
  };

  const commitAndSubmit = () => {
    nameRef?.commitComposition?.();
    submit();
  };

  const isDisabled = () =>
    draft().trim().length === 0 || (props.mode === "document" && selectedBookId() === null);

  return (
    <View class="gap-3">
      <Field
        ref={(node) => (nameRef = node)}
        label="名称"
        placeholder="输入名称…"
        autoFocus={true}
        value={draft()}
        error={failed() ? "无法创建，请检查工作区后重试。" : null}
        onChange={(value) => {
          draft.set(value);
          failed.set(false);
        }}
        onSubmit={commitAndSubmit}
      />
      <If when={props.mode === "document"}>
        <View class="gap-2">
          <Text class="text-sm text-fg-muted">归属知识库</Text>
          <If
            when={books().length > 0}
            else={
              <Button variant="soft" label="先创建知识库…" onPress={() => openCreate("book")} />
            }
          >
            <Select
              testID="create-doc-book-select"
              label="归属知识库"
              placeholder="选择知识库"
              items={books().map((book) => ({ value: String(book.id), title: book.name }))}
              value={selectedBookId() === null ? null : String(selectedBookId())}
              onChange={(next) => selectedBookId.set(next === null ? null : Number(next))}
            />
          </If>
        </View>
      </If>
      <View class="flex-row justify-end">
        <Button variant="primary" label="创建" disabled={isDisabled()} onPress={commitAndSubmit} />
      </View>
    </View>
  );
}

function CreateDialogBody(props: { mode: "menu" | "task" | "book" | "document" | "templates" }) {
  const title = () => {
    switch (props.mode) {
      case "task":
        return "新建任务";
      case "book":
        return "新建知识库";
      case "document":
        return "新建文档";
      case "templates":
        return "模板中心";
      default:
        return "快速新建";
    }
  };

  const close = () => {
    pendingTemplateSignal.set(null);
    closeCreate();
  };

  const customTemplates = computed(() => {
    workspaceRevision();
    return workspaceInstance()?.customTemplates() ?? [];
  });

  return (
    <Dialog
      open={true}
      title={title()}
      onOpenChange={(open) => {
        if (!open) close();
      }}
      onCancel={close}
      footer={<Button variant="soft" label="关闭" onPress={close} />}
    >
      <If when={props.mode === "menu"}>
        <View class="gap-1">
          <CreateChoice
            icon="tasks"
            label="新建任务"
            onPress={() => {
              pendingTemplateSignal.set(null);
              openCreate("task");
            }}
          />
          <CreateChoice
            icon="project"
            label="新建项目"
            onPress={() => {
              close();
              openOrFocus({ kind: "projectEditor", id: null });
            }}
          />
          <CreateChoice icon="books" label="新建知识库" onPress={() => openCreate("book")} />
          <CreateChoice
            icon="document"
            label="新建文档"
            onPress={() => {
              pendingTemplateSignal.set(null);
              openCreate("document");
            }}
          />
          <CreateChoice
            icon="note"
            label="新建小记"
            onPress={() => {
              close();
              openOrFocus({ kind: "quickNotes" });
            }}
          />
        </View>
      </If>
      <If when={props.mode === "templates"}>
        <View class="gap-1">
          <Each of={KanonRuntime.documentTemplates()} key={(tpl) => tpl.title}>
            {(tpl) => (
              <CreateChoice
                icon="document"
                label={`${tpl().title} · ${tpl().sections.join(" / ")}`}
                onPress={() => openDocumentCreateWithTemplate(tpl())}
              />
            )}
          </Each>
          <If when={customTemplates().length > 0}>
            <View class="mt-2 gap-1 border-t border-border-subtle pt-2">
              <Text class="px-2 text-xs font-medium text-fg-muted">自定义模板</Text>
              <Each of={customTemplates()} key={(tpl) => tpl.id}>
                {(tpl) => (
                  <View class="flex-row items-center gap-1">
                    <View class="min-w-0 flex-1">
                      <CreateChoice
                        icon="document"
                        label={tpl().title}
                        accessibilityLabel={`使用模板 ${tpl().title}`}
                        onPress={() =>
                          openDocumentCreateWithTemplate({
                            title: tpl().title,
                            sections: [],
                            markdown: tpl().markdown,
                          })
                        }
                      />
                    </View>
                    <PanelIconButton
                      icon="trash"
                      label={`删除模板 ${tpl().title}`}
                      onPress={() => requireWorkspace().deleteCustomTemplate(tpl().id)}
                    />
                  </View>
                )}
              </Each>
            </View>
          </If>
        </View>
      </If>
      <If when={props.mode === "task" || props.mode === "book" || props.mode === "document"}>
        <CreationForm mode={props.mode as "task" | "book" | "document"} />
      </If>
    </Dialog>
  );
}

/** Modal Quick Create dialog supporting Menu, Task, Book, Document, and Templates. */
export function CreateDialogHost() {
  return <If when={createMode()}>{(mode) => <CreateDialogBody mode={mode()} />}</If>;
}
