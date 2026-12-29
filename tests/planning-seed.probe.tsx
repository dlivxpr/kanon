import { KanonRuntime, KanonWorkspace } from "kanon-native";
import { mount, signal, Text, View } from "nsh";

import { BareButton } from "../src/ui";

const status = signal("idle");

function seedCarryover() {
  const path = KanonRuntime.defaultWorkspacePath();
  if (!path) throw new Error("missing workspacePath");
  const ws = KanonWorkspace.open(path, "2026-11-19 08:30");
  try {
    ws.createTask({
      title: "结转检查",
      priority: "high",
      scheduledDate: "2026-11-19",
      scheduledTime: "08:30",
      dueDate: "2026-11-22",
      dueTime: "17:00",
    });
    ws.createTask({
      title: "已完成昨日任务",
      status: "done",
      scheduledDate: "2026-11-19",
      scheduledTime: "11:00",
    });
    status.set("carryover-done");
  } finally {
    ws.dispose();
  }
}

function seedUpcoming() {
  const path = KanonRuntime.defaultWorkspacePath();
  if (!path) throw new Error("missing workspacePath");
  const ws = KanonWorkspace.open(path, "2026-11-20 09:00");
  try {
    ws.createTask({
      title: "明日规划",
      priority: "high",
      scheduledDate: "2026-11-21",
      scheduledTime: "10:00",
      dueDate: "2026-11-21",
      dueTime: "18:00",
    });
    ws.createTask({
      title: "周日复盘",
      priority: "medium",
      scheduledDate: "2026-11-22",
    });
    ws.createTask({
      title: "下周发布",
      priority: "low",
      scheduledDate: "2026-11-25",
    });
    status.set("upcoming-done");
  } finally {
    ws.dispose();
  }
}

function seedTasksMany() {
  const path = KanonRuntime.defaultWorkspacePath();
  if (!path) throw new Error("missing workspacePath");
  const ws = KanonWorkspace.open(path, "2026-11-20 09:00");
  try {
    const project = ws.createProject("核心迁移", "#3b82f6", "📦", null, null);
    // Overdue task
    ws.createTask({
      title: "逾期修复 000",
      priority: "high",
      scheduledDate: "2026-11-18",
      dueDate: "2026-11-18",
    });
    // Today task
    const todayTask = ws.createTask({
      title: "今天站会 001",
      priority: "high",
      projectId: project.id,
      scheduledDate: "2026-11-20",
      scheduledTime: "09:30",
    });
    ws.addSubtask(todayTask.task.id, "同步进度");
    ws.addSubtask(todayTask.task.id, "确认阻塞");
    // Upcoming tasks
    ws.createTask({
      title: "即将到来 002",
      priority: "medium",
      scheduledDate: "2026-11-23",
    });
    // Unscheduled project task (belongs in 未排期, NOT 收件箱)
    ws.createTask({
      title: "项目未排期 003",
      priority: "low",
      projectId: project.id,
    });
    // 60 Inbox tasks so Tasks list virtualizes and recycles cells across scroll jumps.
    for (let i = 0; i < 60; i++) {
      const padded = String(i).padStart(3, "0");
      ws.createTask({
        title: `收件箱任务 ${padded}`,
        priority: i % 5 === 0 ? "high" : "none",
      });
    }
    // Completed and cancelled tasks
    ws.createTask({
      title: "已完成任务 098",
      status: "done",
    });
    ws.createTask({
      title: "已取消任务 099",
      status: "cancelled",
    });
    status.set("many-done");
  } finally {
    ws.dispose();
  }
}

function PlanningSeedProbe() {
  return (
    <View class="gap-2 p-4">
      <Text testID="seed-status">{status()}</Text>
      <BareButton testID="seed-carryover" accessibilityLabel="seed-carryover" onPress={seedCarryover}>
        <Text>seed-carryover</Text>
      </BareButton>
      <BareButton testID="seed-upcoming" accessibilityLabel="seed-upcoming" onPress={seedUpcoming}>
        <Text>seed-upcoming</Text>
      </BareButton>
      <BareButton testID="seed-many" accessibilityLabel="seed-many" onPress={seedTasksMany}>
        <Text>seed-many</Text>
      </BareButton>
    </View>
  );
}

mount(PlanningSeedProbe);
