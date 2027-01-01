import { mount, Scroll, signal, Text, View } from "nsh";

import { activeRoute, routeTitle, searchOpen, setSearchOpen } from "../src/store";
import {
  AlertDialog,
  Button,
  Chip,
  ChromeButton,
  type CommandItem,
  ContextMenu,
  confirmAction,
  DatePicker,
  Dialog,
  DragPreviewCapsule,
  density,
  EmptyState,
  Field,
  ICON_NAMES,
  Icon,
  InlineCheckbox,
  ListRow,
  Menu,
  MenuDangerItem,
  MenuItem,
  MenuSeparator,
  NavTab,
  NavTabs,
  OverdueBadge,
  Panel,
  PanelIconButton,
  Popover,
  SearchDialog,
  SectionHeading,
  SectionTab,
  SectionTabs,
  SegmentedControl,
  Select,
  Sheet,
  Submenu,
  Switch,
  TaskCircle,
  Textarea,
  TimeField,
} from "../src/ui";

const pressCount = signal(0);
const lastAction = signal("none");
const fieldValue = signal("");
const fieldError = signal<string | null>(null);
const filterCodeValue = signal("");
const textareaValue = signal("");
const switchOn = signal(false);
const checkboxOn = signal(false);
const taskDone = signal(false);
const timeValue = signal<string | null>("09:30");
const dateValue = signal<string | null>("2026-11-20");
const selectValue = signal<string | null>("coral");
const segmentTrack = signal<"list" | "board">("list");
const segmentPill = signal<"all" | "high" | "done">("all");
const sectionChoice = signal<"overview" | "tasks" | "board">("overview");
const navChoice = signal<"general" | "appearance">("general");
const popoverOpen = signal(false);
const dialogOpen = signal(false);
const sheetOpen = signal(false);
const paletteQuery = signal("");
const alertResult = signal("pending");

const PALETTE_ITEMS: CommandItem[] = [
  { id: "cmd:new-task", label: "新建任务", group: "命令" },
  { id: "cmd:settings", label: "打开设置", group: "命令" },
];

const SELECT_ITEMS = [
  { value: "coral", title: "珊瑚红" },
  { value: "cobalt", title: "钴蓝" },
  { value: "green", title: "语雀绿" },
];

function record(label: string) {
  lastAction.set(label);
}

function Harness() {
  const paletteFiltered = () =>
    PALETTE_ITEMS.filter((item) => item.label.includes(paletteQuery().replace(/^>/, "").trim()));

  return (
    <View testID="harness-root" class="flex-1 bg-background">
      <View
        testID="harness-topbar"
        class="flex-row items-center gap-2 border-b border-shell-border bg-shell-bg px-3 py-2"
      >
        <ChromeButton icon="sidebar" label="切换侧栏" onPress={() => record("chrome-sidebar")} />
        <PanelIconButton icon="plus" label="添加项" onPress={() => record("panel-plus")} />
        <Button
          testID="btn-primary"
          variant="primary"
          label="主按钮"
          icon="plus"
          onPress={() => {
            pressCount.update((n) => n + 1);
            record("primary");
          }}
        />
        <Button
          testID="btn-positive"
          variant="positive"
          label="保存"
          onPress={() => record("positive")}
        />
        <Button testID="btn-soft" variant="soft" label="次要" onPress={() => record("soft")} />
        <Button testID="btn-ghost" variant="ghost" label="幽灵" onPress={() => record("ghost")} />
        <Button
          testID="btn-danger"
          variant="danger"
          label="危险"
          onPress={() => record("danger")}
        />
        <Button
          testID="btn-disabled"
          variant="soft"
          label="禁用"
          disabled={true}
          onPress={() => record("should-not-fire")}
        />
      </View>

      <Scroll class="flex-1">
        <View class="gap-4 p-4">
          <View class="flex-row flex-wrap items-center gap-2">
            <Text testID="press-count">{String(pressCount())}</Text>
            <Text testID="last-action">{lastAction()}</Text>
            <Text testID="alert-result">{alertResult()}</Text>
            <Text testID="select-value">{selectValue() ?? "none"}</Text>
            <Text testID="segment-track-val">{segmentTrack()}</Text>
            <Text testID="segment-pill-val">{segmentPill()}</Text>
            <Text testID="section-tab-val">{sectionChoice()}</Text>
            <Text testID="nav-tab-val">{navChoice()}</Text>
            <Text testID="switch-val">{String(switchOn())}</Text>
            <Text testID="checkbox-val">{String(checkboxOn())}</Text>
            <Text testID="task-done-val">{String(taskDone())}</Text>
            <Text testID="density-val">{density()}</Text>
            <Text testID="date-val">{dateValue() ?? "none"}</Text>
            <Text testID="icon-count">{String(ICON_NAMES.length)}</Text>
            <Text testID="active-route-title">{routeTitle(activeRoute())}</Text>
          </View>

          <Panel testID="controls-panel" class="gap-3 p-4">
            <SectionHeading label="表单与控件" />
            <Field
              label="任务名称"
              value={fieldValue()}
              error={fieldError()}
              help="请输入简短标题"
              onChange={(v) => {
                fieldValue.set(v);
                if (v.trim()) fieldError.set(null);
              }}
              onSubmit={() => {
                if (!fieldValue().trim()) fieldError.set("请输入名称。");
                else record(`submit:${fieldValue()}`);
              }}
            />
            <Field
              testID="non-prose-field"
              label="标签筛选"
              placeholder="输入标签代码"
              autoCorrect={false}
              spellCheck={false}
              value={filterCodeValue()}
              onChange={filterCodeValue.set}
            />
            <Textarea
              accessibilityLabel="备注"
              placeholder="输入备注"
              value={textareaValue()}
              onChange={({ value }) => textareaValue.set(value)}
            />
            <View class="flex-row items-center gap-4">
              <Switch label="启用提醒" checked={switchOn()} onChange={switchOn.set} />
              <InlineCheckbox label="清单项" checked={checkboxOn()} onChange={checkboxOn.set} />
              <TaskCircle
                testID="task-circle"
                checked={taskDone()}
                label="完成 示例任务"
                onToggle={() => taskDone.update((v) => !v)}
              />
              <TimeField label="提醒时间" value={timeValue()} onChange={timeValue.set} />
              <DatePicker
                testID="sample-date-picker"
                label="测试日期"
                value={dateValue()}
                cleanable={true}
                clearLabel="清除测试日期"
                onChange={dateValue.set}
              />
              <Select
                testID="accent-select"
                label="强调色"
                items={SELECT_ITEMS}
                value={selectValue()}
                onChange={selectValue.set}
              />
            </View>

            <View class="flex-row flex-wrap items-center gap-3">
              <SegmentedControl
                label="视图切换"
                kind="track"
                options={[
                  { value: "list", label: "列表" },
                  { value: "board", label: "看板" },
                ]}
                value={segmentTrack()}
                onChange={segmentTrack.set}
              />
              <SegmentedControl
                label="筛选标签"
                kind="pills"
                options={[
                  { value: "all", label: "全部" },
                  { value: "high", label: "高优先级" },
                  { value: "done", label: "已完成" },
                ]}
                value={segmentPill()}
                onChange={segmentPill.set}
              />
            </View>

            <SectionTabs label="项目视图">
              <SectionTab
                label="概览与里程碑"
                selected={sectionChoice() === "overview"}
                onPress={() => sectionChoice.set("overview")}
              />
              <SectionTab
                label="任务列表"
                selected={sectionChoice() === "tasks"}
                onPress={() => sectionChoice.set("tasks")}
              />
              <SectionTab
                label="看板"
                selected={sectionChoice() === "board"}
                onPress={() => sectionChoice.set("board")}
              />
            </SectionTabs>

            <NavTabs label="设置分类">
              <NavTab
                icon="settings"
                label="通用"
                selected={navChoice() === "general"}
                onPress={() => navChoice.set("general")}
              />
              <NavTab
                icon="sun"
                label="外观"
                selected={navChoice() === "appearance"}
                onPress={() => navChoice.set("appearance")}
              />
            </NavTabs>

            <View class="flex-row flex-wrap items-center gap-2">
              <Menu trigger={<Button variant="soft" label="操作菜单" />}>
                <MenuItem label="重命名" icon="note" onSelect={() => record("menu-rename")} />
                <Submenu label="移动" icon="folder">
                  <MenuItem label="移到今天" onSelect={() => record("submenu-today")} />
                </Submenu>
                <MenuSeparator />
                <MenuDangerItem
                  label="移入回收站"
                  icon="trash"
                  onSelect={() => record("menu-trash")}
                />
              </Menu>

              <ContextMenu
                trigger={
                  <View
                    testID="ctx-target"
                    class="rounded-(--radius-row) bg-control-bg px-3 py-1.5"
                  >
                    <Text class="text-sm text-fg-primary">右键目标</Text>
                  </View>
                }
              >
                <MenuItem label="复制链接" onSelect={() => record("ctx-copy")} />
              </ContextMenu>

              <Popover
                open={popoverOpen()}
                onOpenChange={(e) => popoverOpen.set(e.open)}
                trigger={
                  <Button
                    variant="soft"
                    label="打开浮层"
                    selected={popoverOpen()}
                    hasPopup={true}
                    expanded={popoverOpen()}
                  />
                }
              >
                <View class="w-48 gap-2 p-2">
                  <Text class="text-sm text-popover-foreground">浮层内容</Text>
                </View>
              </Popover>

              <Button variant="soft" label="打开对话框" onPress={() => dialogOpen.set(true)} />
              <Button variant="soft" label="打开侧面板" onPress={() => sheetOpen.set(true)} />
              <Button variant="soft" label="打开搜索" onPress={() => setSearchOpen(true)} />
              <Button
                testID="btn-trigger-field-error"
                size="sm"
                variant="soft"
                label="触发字段错误"
                onPress={() => fieldError.set("请输入名称。")}
              />
              <Button
                variant="danger"
                label="触发确认框"
                onPress={async () => {
                  const ok = await confirmAction({
                    title: "删除测试项？",
                    description: "此操作无法撤销。",
                    confirmLabel: "删除",
                  });
                  alertResult.set(ok ? "confirmed" : "cancelled");
                }}
              />
              <Button
                testID="btn-alert-dialog-show"
                variant="soft"
                label="原生提醒框"
                onPress={async () => {
                  const res = await AlertDialog.show({
                    title: "确认操作？",
                    description: "演示 AlertDialog.show 门面。",
                    actions: [
                      { id: "cancel", label: "取消", role: "cancel" },
                      { id: "confirm", label: "继续", role: "destructive" },
                    ],
                  });
                  alertResult.set(res.action === "confirm" ? "show-confirmed" : "show-cancelled");
                }}
              />
            </View>

            <View class="flex-row flex-wrap items-center gap-2">
              <Chip label="设计" tone="info" />
              <OverdueBadge />
              <DragPreviewCapsule icon="tasks" label="拖拽示例" />
            </View>

            <ListRow testID="sample-row">
              <Icon name="tasks" size={16} color="accent-ink" />
              <Text class="text-sm text-fg-primary">示例任务行</Text>
            </ListRow>
            <EmptyState title="暂无内容" hint="点击新建开始" />

            <View testID="icon-gallery" class="flex-row flex-wrap gap-1">
              <Each of={ICON_NAMES} key={(n) => n}>
                {(name) => <Icon name={name()} size={16} testID={`icon-${name()}`} />}
              </Each>
            </View>
          </Panel>
        </View>
      </Scroll>

      <Dialog
        open={dialogOpen()}
        title="新建示例"
        description="这是一个对话框测试。"
        onOpenChange={dialogOpen.set}
        footer={
          <>
            <Button variant="soft" label="取消" onPress={() => dialogOpen.set(false)} />
            <Button
              variant="primary"
              label="确定"
              onPress={() => {
                record("dialog-ok");
                dialogOpen.set(false);
              }}
            />
          </>
        }
      >
        <Text class="text-sm text-fg-body">对话框正文</Text>
      </Dialog>

      <Sheet open={sheetOpen()} title="辅助面板" side="right" onOpenChange={sheetOpen.set}>
        <View class="gap-2 p-4">
          <Text class="text-sm text-fg-primary">侧面板内容</Text>
        </View>
      </Sheet>

      <SearchDialog
        open={searchOpen()}
        items={paletteFiltered()}
        query={paletteQuery()}
        onQueryChange={paletteQuery.set}
        onSelect={(id) => {
          record(`palette:${id}`);
          setSearchOpen(false);
        }}
        onClose={() => {
          paletteQuery.set("");
          setSearchOpen(false);
        }}
      />
    </View>
  );
}

mount(() => <Harness />);
