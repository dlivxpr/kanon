# kanon

Kanon 是一款面向 Windows 和 macOS 的纯 Rust 应用，基于 [Native Shell 0.8.0](https://github.com/longbridge/nsh/releases/tag/v0.8.0)。`nsh.json` 将 `src/lib.rs` 中的 `App` 指定为 Rust 根组件。

从源码开发时，通过 [rustup](https://rustup.rs/) 安装稳定版 Rust。NSH 0.8.0 要求 Rust 1.97 或更新版本。macOS 需要 Xcode Command Line Tools，Windows 需要 Visual Studio Build Tools 的 C++ 桌面开发工作负载和 Windows SDK。

安装与 `Cargo.toml` 中 `nsh-*` 依赖同版本的 NSH CLI。官方脚本默认安装最新版本，设置 `NSH_VERSION` 可指定版本。[NSH 安装指南](https://nsh.dev/docs/installation.md#installing-a-release)

```sh
# macOS
curl -fsSL https://github.com/longbridge/nsh/releases/download/v0.8.0/install.sh | NSH_VERSION=v0.8.0 sh
export PATH="$HOME/.local/bin:$PATH"
```

```powershell
# Windows PowerShell
$env:NSH_VERSION = 'v0.8.0'
irm https://github.com/longbridge/nsh/releases/download/v0.8.0/install.ps1 | iex
```

Windows 安装后可在新的终端运行 `nsh --version`，确认版本为 `0.8.0`。从项目根目录运行以下命令。

```sh
nsh run                      # 在当前平台运行桌面应用
nsh check                    # 检查 Rust crate，并对 App.test.tsx 做类型检查
nsh test                     # 运行 Rust 测试和无头 App.test.tsx 测试
nsh test nsh.json --trace    # 查看无头运行的挂载内容与每次提交的耗时
nsh package --target windows # 在 macOS 上改用 --target macos
```

`nsh run` 和 `nsh package` 使用 Rust 根组件，应用无需打包 QuickJS。修改 Rust 代码后，`nsh run` 会重新构建并启动应用。要在真实平台运行 `App.test.tsx`，使用 `nsh test --target windows` 或 `nsh test --target macos`。

```sh
cargo run
```

`cargo run` 通过 Win32 或 AppKit 直接启动桌面应用。`nsh` 命令则使用 Cargo 构建各平台的 runner。升级时请同步 `nsh.json`、`Cargo.toml` 与所用的 NSH CLI 版本。

原生后端启用 `svg` 来绘制窗口与导航图标，图标描边通过 `currentColor` 使用应用主题色。保留系统标题栏按钮，并通过 NSH 提供的标题栏内边距安排内容。

应用图标的源文件是 `assets/kanon.svg`。NSH 打包时在两个平台使用 `assets/kanon.png`，Windows 原生启动器使用包含多种分辨率的 `assets/kanon.ico`。

可从 [GitHub Releases](https://github.com/dlivxpr/kanon/releases) 下载桌面安装包。**Package desktop** 工作流产出 Windows x64 安装器和便携 ZIP，以及同时支持 Apple 芯片和 Intel 的 macOS DMG。macOS 应用采用 ad hoc 签名，未经过公证。

在 Windows 上本地生成安装器需要 Inno Setup 6。在 macOS 上构建通用 `.app`，先运行 `rustup target add aarch64-apple-darwin x86_64-apple-darwin`，再运行 `nsh package --target macos --arch universal`。

早期开发包使用 `com.example.kanon`，拥有独立的工作区。切换到发布版前请导出备份。安装过 Windows 预览版的用户，请先备份并卸载预览版，再安装发布版。使用 **恢复到新副本** 打开备份，避免覆盖发布版的工作区。

使用 **设置 → 数据与备份 → 导出备份** 将完整的 SQLite 快照保存到新文件。**恢复到新副本** 会打开一个使用新文件的 Kanon 窗口，保留当前工作区和快照原样。也可以复制快照，将 `KANON_WORKSPACE_PATH` 指向该副本再启动应用。请单独保留原始备份。

NSH 生成的文件位于 `.nsh/`，其中 `.nsh/rust/` 存放 runner 源码，`.nsh/out/` 是打包的默认输出目录。
Cargo 默认使用 `target/`，也支持已有的 `CARGO_TARGET_DIR` 设置。

也可使用 NSH 开发时采用的 [huacnlee/cargo](https://github.com/huacnlee/cargo)。这个 Cargo fork 可在项目与 Git worktree 之间复用依赖构建产物，并自动管理 `~/.cargo/targets/` 的大小。构建后的二进制文件仍放在 `target/`。安装会替换 `~/.cargo/bin/cargo`，该项目的 README 提供还原 rustup 默认 Cargo 的方法。

```sh
curl -fsSL https://huacnlee.github.io/cargo/install.sh | sh     # Windows：irm https://huacnlee.github.io/cargo/install.ps1 | iex
```
