---
status: accepted
---

# 采用 TSX 与 `ext/kanon-native` 混合架构，领域与富文本编辑器核心留 Rust、业务界面归 TSX

Kanon 早期采用纯 Rust 模式构建全部桌面界面，但随着界面迭代加快，每次调整布局与交互都需要重新编译和重启原生进程。我们已将 Kanon 完整切换为 NSH 混合模式：根目录 `App.tsx` 与 `src/` 使用 TSX 编写全部 17 条工作台路由与桌面界面以获得热更新能力，同时将纯 Rust 领域层、SQLite 持久化和富文本编辑画布封装为独立 nshm crate `ext/kanon-native`（通过 `nsh.json` `"dependencies"` 路径依赖引入）。

## Considered Options

- **继续保持纯 Rust 模式**：无 JS 运行时开销且可 `cargo run` 直跑 `src/main.rs`，但所有 UI 改动都需要完整重新编译并重启，界面探索与样式微调效率较低。
- **连同 `RichEditor` 编辑器一起全部迁至 TSX**：虽然 NSH 0.12.0 已向 TSX 暴露 `RichEditor` 与 `addNodeView`，但 Kanon 文档编辑核心已在 Rust 侧深度集成自定义 `Schema`（`taskCard` 与 `@` 提及编解码）、单编辑锁、防抖自动保存与通过 macOS/Windows 真机验收的 IME 组合态保护，全部重写成本高且容易引入选区与输入法回归。
- **Rust 继续持有完整应用级 `Store`（含标签页、侧栏、弹窗等 UI 状态）**：会导致 TSX 调整交互时频繁跨语言修改 Rust 契约，削弱混合模式的热更新优势。

## Consequences

- **极简的原生导出契约**：`ext/kanon-native/src/lib.rs` 中唯一的 `#[native_module("kanon-native")]` 仅导出三项接口——`<DocumentCanvas />` 组件、`KanonRuntime` 模块与 `KanonWorkspace` 类；其余旧版 Rust 界面模块（`today/`、`upcoming/`、`tasks/`、`projects/`、`kb/`、`shell/`、旧版 `desktop.rs`、多余 `ui/` 控件、`LegacyApp`、`LegacyRouteView`）及 `tests/ui/` 均已退役删除。
- **严格的单侧状态所有权**：Rust `KanonWorkspace`（`#[class]`）独占 SQLite 工作区、领域规则、时钟适配器（`clock.rs`）、文档单编辑锁（`bridge/editor_locks.rs`）、检查点与四个独立 `Signal`（`revision`、`preferencesRevision`、`editorRevision`、`clockNow`）；偏好写入仅递增 `preferencesRevision`，避免触发全工作区列表重查。TSX 通过只读 `Accessor` 订阅变化，独占标签页、侧栏、面板、弹窗、表单草稿及所有工作台路由状态，杜绝双写漂移。
- **高内聚编辑器边界**：文档阅读与编辑画布（`<DocumentCanvas />`）采用 `#[component(methods = DocumentCanvasApi)]` 暴露 `jumpToHeading(ordinal)` 与 `openFind(replace)` 命令式方法，查找/替换、块插入目录、模板（通过 `KanonRuntime.documentTemplates()` 单源导出）、Markdown/归档编解码、文档级快捷键（`document/keymap.rs`）和自动保存会话留在 `ext/kanon-native`；文档页外框、版本历史抽屉、导出对话框、大纲弹层与上下文面板由 TSX 承接。
- **桌面能力与动态主题分工**：窗口、托盘、macOS 应用菜单与 Dock 菜单、全局快捷键与提醒通知在 TSX `src/desktop/` 与 `src/shell/` 中直接驱动界面；`zh-CN` locale 固定（`nsh/i18n` 的 `setLocale("zh-CN")`）、外观模式覆盖（`nsh` 的 `setColorScheme`）与静态完成提示音预加载播放（`assets/completion-tone.wav` + `src/desktop/sound.ts` 通过 `Sound.load` 启动预加载，失败静默降级）均已迁回 NSH 0.12.0 内置 TSX API，并移除 `ext/kanon-native/src/sound.rs` 与 `KanonRuntime` 的 `pinLocale`、`setColorScheme`、`completionSoundWav`、`playCompletionSound`。基于 `set_tokens` 的动态主题引擎（含系统强调色 WCAG AA 推导算法、强调色与字号预设）、共享文档模板（`documentTemplates`）和默认工作区路径解析（`defaultWorkspacePath`）保留在 Rust `KanonRuntime`（`#[module]`），一次写入同步生效于 TSX 与 Rust 组件。
- **运行与测试分工**：已移除纯 Rust 专用的 `src/main.rs`，统一通过 `nsh run` / `nsh package` 构建 macOS 与 Windows 桌面端；采用 4 层测试金字塔——TS 纯逻辑单测与 `src/**/*.test.ts` 同目录放置，Rust 领域/桥接/声明契约测试在 `ext/kanon-native` 用 `cargo test` 验证，界面交互/拖拽/快捷键/时钟与重启持久化旅程通过模块化 `tests/*.test.tsx` 在 `nsh test` 下运行，原生输入法组合由 `EditorComposition.test.tsx --target macos|windows` 守护。
