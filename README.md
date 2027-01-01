# kanon

Kanon 是一款面向 Windows 和 macOS 的桌面应用，基于 [Native Shell 0.12.0](https://github.com/longbridge/nsh/releases/tag/v0.12.0) 混合架构（TSX + Rust）：全部 17 条工作台界面路由、桌面壳层、`zh-CN` locale 固定、外观模式切换与预加载完成音效在根目录 `App.tsx` 和 `src/` 中使用 TSX 编写以支持热更新；纯 Rust 领域层、SQLite 持久化、动态 `set_tokens` 主题引擎与富文本编辑画布 `<DocumentCanvas />` 封装在 `ext/kanon-native/` 中（见 [ADR-0004](docs/adr/0004-hybrid-tsx-rust-architecture.md)）。

从源码开发时，通过 [rustup](https://rustup.rs/) 安装稳定版 Rust。NSH 0.12.0 要求 Rust 1.97 或更新版本。macOS 需要 Xcode Command Line Tools，Windows 需要 Visual Studio Build Tools 的 C++ 桌面开发工作负载和 Windows SDK。

安装与 `ext/kanon-native/Cargo.toml` 中 `nsh-*` 依赖同版本的 NSH CLI。官方脚本默认安装最新版本，设置 `NSH_VERSION` 可指定版本。[NSH 安装指南](https://nsh.dev/docs/installation.md#installing-a-release)

```sh
# macOS
curl -fsSL https://github.com/longbridge/nsh/releases/download/v0.12.0/install.sh | NSH_VERSION=v0.12.0 sh
export PATH="$HOME/.local/bin:$PATH"
```

```powershell
# Windows PowerShell
$env:NSH_VERSION = 'v0.12.0'
irm https://github.com/longbridge/nsh/releases/download/v0.12.0/install.ps1 | iex
```

Windows 安装后可在新的终端运行 `nsh --version`，确认版本为 `0.12.0`。从项目根目录运行以下命令。

```sh
nsh run                      # 在当前平台运行桌面应用（TSX 热更新，Rust 改动自动重编重启）
nsh check --format json      # 检查 ext/kanon-native 并对 TSX 代码和测试做类型检查（CI 强制零错误零警告）
nsh build                    # 编译 native crate 并打包 App.tsx 到 .nsh/out/
biome check .                # 检查 TSX/TS/JSON 代码格式与 lint（Biome 2.6.12）
nsh test                     # 运行 ext/kanon-native 的 cargo test、src/**/*.test.ts 与 tests/*.test.tsx
nsh package --target windows # 在 macOS 上改用 --target macos --arch universal --sign -
```

升级 NSH 时请同步 `nsh.json`、`ext/kanon-native/Cargo.toml` 与所用的 NSH CLI 版本。

应用图标源文件是 `assets/kanon.svg`，`nsh package` 会直接生成两个平台的应用图标。原生后端启用 `svg`、`rich-editor`、`highlight`、`math` 以支持主题化图标、富文本编辑器与数学公式渲染。

可从 [GitHub Releases](https://github.com/dlivxpr/kanon/releases) 下载桌面安装包。**Package desktop** 工作流产出 Windows x64 安装器和便携 ZIP（Windows 卸载程序默认保留本地 SQLite 工作区数据），以及同时支持 Apple 芯片和 Intel 的 macOS DMG。macOS 应用通过 `--sign -` 采用 ad hoc 签名，未经过公证。

在 Windows 上本地生成安装器需要 Inno Setup 6。在 macOS 上构建通用 `.app`，先运行 `rustup target add aarch64-apple-darwin x86_64-apple-darwin`，再运行 `nsh package --target macos --arch universal --sign -`。

使用 **设置 → 数据与备份 → 导出备份** 将完整的 SQLite 快照保存到新文件。**恢复到新副本** 会将备份恢复到一个新文件并显示完成提示，不会打开第二个窗口，当前工作区和原始备份均保持不变。也可以复制快照，将 `KANON_WORKSPACE_PATH` 指向该副本再启动应用。请单独保留原始备份。

NSH 生成的文件位于 `.nsh/`（包括 `.nsh/types/kanon-native.d.ts`、runner 源码和 `.nsh/out/` 打包产物）。Cargo 默认使用 `target/`，也支持已有的 `CARGO_TARGET_DIR` 设置。不要手动编辑或提交 `.nsh/` 或 `target/`。

也可使用 NSH 开发时采用的 [huacnlee/cargo](https://github.com/huacnlee/cargo)，在项目与 Git worktree 之间复用依赖构建产物。

## 按改动选择测试

Kanon 采用 4 层测试金字塔：

| 层级 / 改动                                        | 从哪里开始                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| -------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. 纯 TS 状态、路由、快捷键、日期与解析逻辑        | 与源码同目录的 `src/**/*.test.ts`（`tabs`、`shell`、`keymap`、`menus`、`reminders`、`date`、`quick-notes/parse`、`kb/tree`）。                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| 2. 工作区规则、SQLite 读写、编辑锁、迁移或备份恢复 | [ext/kanon-native/tests/workspace.rs](ext/kanon-native/tests/workspace.rs)、[ext/kanon-native/tests/bridge.rs](ext/kanon-native/tests/bridge.rs)、[ext/kanon-native/tests/declarations.rs](ext/kanon-native/tests/declarations.rs) 与 `src/` 内 Rust 单测（含 `bridge/editor_locks.rs`）。                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| 3. 工作台交互、视图、拖拽、快捷键、时钟与桥接契约  | `tests/*.test.tsx` 模块化测试套件（经 `nsh test` 运行，默认通过 `KanonWorkspace.open` 直接造数）：[planning-controls](tests/planning-controls.test.tsx)、[virtualized-lists](tests/virtualized-lists.test.tsx)、[quick-notes-calendar](tests/quick-notes-calendar.test.tsx)、[collections-controls](tests/collections-controls.test.tsx)、[knowledge-controls](tests/knowledge-controls.test.tsx)、[projects](tests/projects.test.tsx)、[document](tests/document.test.tsx)、[bridge](tests/bridge.test.tsx)、[appearance](tests/appearance.test.tsx)、[dnd](tests/dnd.test.tsx)、[dialogs](tests/dialogs.test.tsx)、[palette-search](tests/palette-search.test.tsx)、[workbench-shortcuts](tests/workbench-shortcuts.test.tsx)、[desktop-integration](tests/desktop-integration.test.tsx)、[live-clock](tests/live-clock.test.tsx)、[ui-controls](tests/ui-controls.test.tsx) 与 [App.test.tsx](App.test.tsx)。 |
| 4. 端到端验收旅程与原生输入法组合                  | [tests/acceptance.test.tsx](tests/acceptance.test.tsx) 覆盖跨模块持久化旅程与窄窗 Escape 叠层；[EditorComposition.test.tsx](EditorComposition.test.tsx) 通过 `--target macos                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | windows` 在原生窗口验证输入法确认与焦点。 |

从仓库根目录运行以下示例：

```sh
(cd ext/kanon-native && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --test workspace)
biome check .
nsh test tests/acceptance.test.tsx
nsh test App.test.tsx --trace                        # 检查首屏挂载批次数与无多余 set_tokens 刷新
nsh test EditorComposition.test.tsx --target macos   # 先设 KANON_WORKSPACE_PATH 指向临时 SQLite 文件
```

无头测试可验证操作后的可见文本、导航、虚拟化回收、拖拽与重开 SQLite 工作区后的持久化状态。涉及原生输入法组合、系统退出或真实键盘焦点时，请在 Windows 和 macOS 的窗口中分别验证；检查外观时请实看浅色和深色模式。每次桌面测试前先将 `KANON_WORKSPACE_PATH` 指向临时目录中的新 SQLite 文件，避免写入日常工作区。
