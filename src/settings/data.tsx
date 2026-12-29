import { KanonWorkspace } from "kanon-native";
import { platform, signal, Text, View } from "nsh";
import { FileDialog, revealPath } from "nsh/desktop";

import {
  liveKnowledgeBases,
  openOrFocus,
  requireWorkspace,
  workspaceInstance,
  workspaceStatus,
} from "../store";
import { Button, Menu, MenuItem, SectionHeading } from "../ui";
import { PreferenceRow, SettingsCard } from "./controls";

interface DataNotice {
  isError: boolean;
  message: string;
  revealTarget: string | null;
}

const BACKUP_FILTERS = [{ name: "Kanon 工作区备份", extensions: ["sqlite3"] }];
const TEXT_IMPORT_FILTERS = [{ name: "Markdown 或文本", extensions: ["md", "markdown", "txt"] }];

function revealLabel(): string {
  return platform.os === "macos" ? "在访达中显示" : "在文件资源管理器中显示";
}

function formatBackupError(err: unknown): string {
  const raw = String(err);
  if (raw.includes("AlreadyExists") || raw.includes("File exists") || raw.includes("EEXIST")) {
    return "文件已存在。请选择一个新文件名。";
  }
  if (raw.includes("[ForeignDatabase]") || raw.includes("[UnknownWorkspace]")) {
    return "这不是兼容的 Kanon 工作区备份。请选择其他备份。";
  }
  if (raw.includes("[NewerWorkspace")) {
    return "此备份需要更新版本的 Kanon。请更新 Kanon 或选择其他备份。";
  }
  if (raw.includes("[DamagedBackup]")) {
    return "备份文件已损坏。请选择其他备份。";
  }
  if (raw.includes("[BrokenBackupRelationships]")) {
    return "备份中的数据关联已损坏。请选择其他备份。";
  }
  if (raw.includes("[Io]")) {
    return "无法写入副本。请检查目标文件夹是否可写。";
  }
  return "无法恢复备份。请检查源文件是否可读、目标文件夹是否可写，再重试。";
}

function formatExportError(err: unknown): string {
  const raw = String(err);
  if (raw.includes("AlreadyExists") || raw.includes("File exists") || raw.includes("EEXIST")) {
    return "文件已存在。请选择一个新文件名。";
  }
  return "无法保存备份。请检查目标文件夹是否可写，然后重试。";
}

function formatImportError(err: unknown): string {
  const raw = String(err);
  if (raw.includes("[InvalidOperation]")) {
    return "请选择 Markdown 或 UTF-8 文本文件。";
  }
  if (raw.includes("4 MiB")) {
    return "文件超过 4 MiB。请拆成多个文档后再导入。";
  }
  if (raw.includes("UTF-8")) {
    return "无法读取 UTF-8 文本。请另存为 UTF-8 后重试。";
  }
  return "无法导入。请确认知识库仍存在、工作区可写，然后重试。";
}

function fileStem(path: string): string {
  const parts = path.split(/[\\/]/);
  const base = parts[parts.length - 1] ?? "kanon";
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(0, dot) : base;
}

function WorkspaceStatusCard() {
  const status = () => workspaceStatus();
  const dbPath = () => workspaceInstance()?.dbPath ?? null;

  const stats = () => [
    { label: "知识库", count: status()?.knowledgeBases ?? 0 },
    { label: "文档", count: status()?.documents ?? 0 },
    { label: "项目", count: status()?.projects ?? 0 },
    { label: "任务", count: status()?.tasks ?? 0 },
    { label: "小记", count: status()?.quickNotes ?? 0 },
  ];

  return (
    <SettingsCard>
      <SectionHeading label="本地工作区状态" />
      <Text class="text-sm text-fg-muted">
        数据不会上传。备份可单独打开，不会覆盖当前工作区。
      </Text>
      <If when={dbPath()}>
        {(path) => (
          <View class="flex-row items-center gap-2">
            <Text class="min-w-0 flex-1 text-sm text-fg-muted">{path()}</Text>
            <Button
              testID="reveal-workspace-path"
              variant="soft"
              label={revealLabel()}
              onPress={() => {
                void revealPath(path());
              }}
            />
          </View>
        )}
      </If>
      <View class="flex-row flex-wrap gap-2">
        <Each of={stats()} key={(item) => item.label}>
          {(item) => (
            <View class="min-w-16 flex-1 gap-1 rounded-(--radius-row) bg-panel-raised p-2">
              <Text class="text-lg font-semibold text-fg-primary tabular-nums">
                {String(item().count)}
              </Text>
              <Text class="text-sm text-fg-muted">{item().label}</Text>
            </View>
          )}
        </Each>
      </View>
    </SettingsCard>
  );
}

/** Settings Data subpage driving native file dialogs and async `KanonWorkspace` backup/restore/import ops. */
export function DataPage() {
  const busy = signal(false);
  const notice = signal<DataNotice | null>(null);

  const runExport = () => {
    if (busy()) return;
    busy.set(true);
    notice.set(null);
    void (async () => {
      try {
        const ws = requireWorkspace();
        const today = ws.clockSnapshot().today;
        const destination = await FileDialog.saveFile({
          title: "导出工作区备份",
          buttonLabel: "导出",
          fileName: `kanon-${today}.sqlite3`,
          filters: BACKUP_FILTERS,
        });
        if (!destination) return;
        try {
          await ws.exportBackup(destination);
          notice.set({
            isError: false,
            message: `备份已保存到 ${destination}`,
            revealTarget: destination,
          });
        } catch (err) {
          notice.set({
            isError: true,
            message: formatExportError(err),
            revealTarget: null,
          });
        }
      } catch {
        notice.set({
          isError: true,
          message: "无法打开保存对话框。请重试。",
          revealTarget: null,
        });
      } finally {
        busy.set(false);
      }
    })();
  };

  const runRestore = () => {
    if (busy()) return;
    busy.set(true);
    notice.set(null);
    void (async () => {
      try {
        const source = await FileDialog.openFile({
          title: "选择 Kanon 工作区备份",
          buttonLabel: "选择备份",
          filters: BACKUP_FILTERS,
        });
        if (!source) return;

        // Inspect candidate backup on Rust blocking thread before prompting destination.
        const inspection = await KanonWorkspace.inspectBackup(source);
        if (!inspection.valid) {
          notice.set({
            isError: true,
            message: formatBackupError(inspection.error ?? "备份文件无效"),
            revealTarget: null,
          });
          return;
        }

        const stem = fileStem(source);
        const destination = await FileDialog.saveFile({
          title: "恢复到新的工作区文件",
          buttonLabel: "恢复副本",
          fileName: `${stem}-恢复.sqlite3`,
          filters: BACKUP_FILTERS,
        });
        if (!destination) return;

        try {
          await KanonWorkspace.restoreBackupCopy(source, destination);
          notice.set({
            isError: false,
            message: `已恢复到 ${destination}，原工作区未更改。`,
            revealTarget: destination,
          });
        } catch (err) {
          notice.set({
            isError: true,
            message: formatBackupError(err),
            revealTarget: null,
          });
        }
      } catch {
        notice.set({
          isError: true,
          message: "无法打开文件对话框。请重试。",
          revealTarget: null,
        });
      } finally {
        busy.set(false);
      }
    })();
  };

  const runImport = (bookId: number) => {
    if (busy()) return;
    busy.set(true);
    notice.set(null);
    void (async () => {
      try {
        const filePath = await FileDialog.openFile({
          title: "导入文本文档",
          buttonLabel: "选择文件",
          filters: TEXT_IMPORT_FILTERS,
        });
        if (!filePath) return;
        try {
          const doc = await requireWorkspace().importTextDocument(bookId, null, filePath, null);
          openOrFocus({ kind: "document", id: doc.id });
        } catch (err) {
          notice.set({
            isError: true,
            message: formatImportError(err),
            revealTarget: null,
          });
        }
      } catch {
        notice.set({
          isError: true,
          message: "无法打开文件对话框。请重试。",
          revealTarget: null,
        });
      } finally {
        busy.set(false);
      }
    })();
  };

  return (
    <View class="gap-3">
      <WorkspaceStatusCard />

      <PreferenceRow
        title="导出完整备份（SQLite）"
        description="包含知识库、文档、项目、任务、小记、历史版本、回收站和偏好设置。请选择一个新文件名。"
        control={
          <Button
            variant="primary"
            label="导出备份"
            disabled={busy()}
            onPress={runExport}
          />
        }
      />

      <PreferenceRow
        title="恢复工作区备份"
        description="选择备份并保存为新文件。原工作区与备份均保持不变。"
        control={
          <Button
            variant="soft"
            label="恢复到新副本…"
            disabled={busy()}
            onPress={runRestore}
          />
        }
      />

      <PreferenceRow
        title="导入文本文档"
        description="将 Markdown 或 UTF-8 文本作为新文档导入，不覆盖现有内容。"
        control={
          <View class="gap-2">
            <Menu
              trigger={
                <Button
                  variant="soft"
                  label="导入到知识库…"
                  disabled={busy() || liveKnowledgeBases().length === 0}
                />
              }
            >
              <Each of={liveKnowledgeBases()} key={(book) => book.id}>
                {(book) => (
                  <MenuItem
                    label={book().name}
                    onSelect={() => runImport(book().id)}
                  />
                )}
              </Each>
            </Menu>
            <If when={liveKnowledgeBases().length === 0}>
              <Text class="text-xs text-fg-muted">请先创建知识库，再导入文档。</Text>
            </If>
          </View>
        }
      />

      <If when={notice()}>
        {(item) => (
          <View class="flex-row flex-wrap items-center gap-2">
            <Text
              role="status"
              class={`text-sm ${item().isError ? "text-danger" : "text-positive"}`}
            >
              {item().message}
            </Text>
            <If when={item().revealTarget}>
              {(path) => (
                <Button
                  testID="reveal-export-path"
                  variant="soft"
                  label={revealLabel()}
                  onPress={() => {
                    void revealPath(path());
                  }}
                />
              )}
            </If>
          </View>
        )}
      </If>
    </View>
  );
}
