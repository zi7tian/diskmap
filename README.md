<div align="center">

<img src="assets/icons/diskmap-512.png" width="92" alt="">

# DiskMap 磁盘地图

**看清磁盘空间去了哪儿，知道哪些能删，也认得出 AI 助手留下的文件。**

[![版本](https://img.shields.io/github/v/release/zi7tian/diskmap?label=%E7%89%88%E6%9C%AC&color=1e87eb)](https://github.com/zi7tian/diskmap/releases/latest)
[![许可证](https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-MIT-33b370)](LICENSE)
[![M8ven Score](https://m8ven.ai/badge/mcp/zi7tian-diskmap-skegpy?v=9d90e81ee3f93a0163de63adb6e3c0b5)](https://m8ven.ai/mcp/zi7tian-diskmap-skegpy?s=readme)

[下载](#下载) | [接入 AI](#让-ai-帮你分析) | [更新记录](CHANGELOG.md) | [English](README.en.md)

<img src="assets/screenshots/demo-zh.webp" width="100%" alt="DiskMap 演示：突出显示 AI 助手的文件，展开 Claude Code 的占用，进入用户文件夹，然后切换主题">

</div>

方框越大，占的空间越多；方框套方框，就是文件夹套文件夹。双击进去，右键返回。
支持 Windows、macOS 和 Linux，界面有中文和英文。**DiskMap 只读取磁盘，不会删除或修改任何文件。**

## 颜色告诉你能不能删

| | 类别 | 里面有什么 | 能删吗 |
|---|---|---|---|
| <img src="assets/colors/core.svg" width="14"> | 系统核心 | 内核、驱动、启动文件、休眠文件 | 不能动 |
| <img src="assets/colors/running.svg" width="14"> | 正在使用 | 运行中的程序和它们打开的文件 | 先关闭程序 |
| <img src="assets/colors/system.svg" width="14"> | 系统文件 | 系统组件、已安装的软件和游戏 | 用卸载程序 |
| <img src="assets/colors/config.svg" width="14"> | 配置文件 | 设置、密钥、登录凭据 | 确认不用了再删 |
| <img src="assets/colors/user.svg" width="14"> | 用户数据 | 文档、照片、视频、项目 | 你自己决定 |
| <img src="assets/colors/cache.svg" width="14"> | 缓存/临时 | 缓存、日志、回收站、更新残留 | 通常可以清理 |
| <img src="assets/colors/agent.svg" width="14"> | AI 助手 | 对话记录、记忆、工作副本、本地模型 | 确认不用了再删 |
| <img src="assets/colors/other.svg" width="14"> | 其他/应用数据 | 软件自己的数据库和存档 | 在对应软件里管理 |

点一个方框，会看到它为什么属于这一类、归哪个软件、谁正在用它，以及该怎么处理。
拿不准的内容不会标成绿色：备份文件、个人文件夹里的日志、混有模型的缓存文件夹，都会提醒你先看一眼。

<details>
<summary>各系统里每种颜色对应的位置</summary>

| 类别 | Windows | macOS | Linux |
|---|---|---|---|
| 系统核心 | 驱动、注册表、休眠文件、还原点 | `/System`、虚拟内存 | `/boot`、内核模块、固件 |
| 正在使用 | 运行中的程序、DLL、映射的文件、页面文件 | 程序和打开的文件 | 程序和打开的文件、交换文件 |
| 系统文件 | `C:\Windows`、Program Files、Steam 游戏 | `/Applications`、Homebrew | pacman、dpkg、rpm 安装的文件 |
| 配置文件 | `.ssh`、`NTUSER.DAT` | `~/Library/Preferences` | `/etc`、`~/.config` |
| 用户数据 | 文档、下载、OneDrive、其他盘上的文件 | 文稿、iCloud 云盘 | 主目录中的个人文件 |
| 缓存/临时 | Temp、更新缓存、`Windows.old` | `~/Library/Caches`、废纸篓 | `~/.cache`、`/var/cache` |
| AI 助手 | `.claude`、`.codex`、`AppData` 里的 Cursor 等 | 同左，位于主目录和 `~/Library` | 同左，位于主目录和 `~/.config` |
| 其他/应用数据 | AppData、ProgramData | `~/Library/Application Support` | `/var/lib`、`~/.local/state` |

</details>

## AI 助手占了多少空间

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/agents-zh-dark.webp">
  <img src="assets/screenshots/agents-zh-light.webp" width="320" align="right" alt="AI 助手留下的文件：Ollama 24.4 GB，Cursor 18.9 GB，Claude Code 12.5 GB，其中临时工作区可清理">
</picture>

AI 编程工具会在好几个地方留下文件：对话记录在主目录，临时工作区在 Temp，聊天数据库藏在 AppData 里，
看起来都像普通缓存。DiskMap 能认出 40 多种工具，按工具合计，再按用途分开：

- **可以清理**：缓存、日志、任务结束后的临时工作区。
- **先看一眼**：对话记录、记忆和技能、工作副本。删掉就找不回来，工作副本里还可能有没提交的改动。
- **可以重新下载**：Ollama、LM Studio、Hugging Face 等下载的模型。

地图上带 ✦ 的文件夹就是它们。能识别 Claude Code、Codex、Cursor、GitHub Copilot、Gemini CLI、Windsurf、
Trae、Kiro、Cline、OpenCode、Qwen Code、Kimi Code、ComfyUI 等。

<br clear="right">

## 七套主题

<img src="assets/screenshots/themes-zh.webp" width="100%" alt="同一张磁盘地图的七套主题：素白、樱、山野、蓝图、深海、墨黑、霓虹">

默认跟随系统的深浅色，在右上角的调色盘里更换。换主题不会改变颜色的含义，
每套主题的八种颜色也都按红绿色觉异常的情况核对过，互相分得清。动画可以关闭。

## 下载

到 **[最新版本](https://github.com/zi7tian/diskmap/releases/latest)** 下载对应的文件。

| 系统 | 文件 | 说明 |
|---|---|---|
| Windows 10/11 | `…-windows-x64-setup.exe` | 安装版，不需要管理员权限 |
| | `…-windows-x64-portable.zip` | 便携版，解压后双击 `DiskMap.exe` |
| macOS 11+ | `…-macos-arm64.dmg` | Apple 芯片 |
| | `…-macos-x64.dmg` | Intel 芯片 |
| Linux | `…-linux-x64.deb` | Debian、Ubuntu：`sudo apt install ./文件名` |
| | `…-linux-x64.rpm` | Fedora：`sudo dnf install ./文件名` |
| | `…-linux-x64.AppImage` | 允许执行后直接打开 |
| | `…-linux-x64.tar.gz` | 解压后运行 `./DiskMap` |

<details>
<summary>第一次打开时的提示</summary>

- **Windows** 提示“已保护你的电脑”时，点“更多信息 → 仍要运行”。界面需要 WebView2，Windows 11 已自带。
- **macOS** 的应用没有经过 Apple 公证，在“系统设置 → 隐私与安全性”里点“仍要打开”。界面还没有在真机上完整试用过，遇到问题欢迎反馈。
- **Linux** 需要 glibc 2.35 或更新版本。AppImage 需要 FUSE 2，没有时加参数 `--appimage-extract-and-run` 运行。
  tar.gz 需要 WebKitGTK 4.1：Debian/Ubuntu 是 `libwebkit2gtk-4.1-0`，Fedora 是 `webkit2gtk4.1`，Arch 是 `webkit2gtk-4.1`。
- 在 Windows 上以管理员身份运行，扫描整个 NTFS 磁盘时会直接读取文件表（MFT），速度更快，也能看到受保护的文件夹。
- 用 2.0 的 MSI 安装过的，请先在“设置 → 应用”里卸载，再安装新版。设置和保存的扫描结果会保留。

</details>

## 让 AI 帮你分析

DiskMap 自带 MCP 服务，接入后可以直接问 Claude、Codex 或 Cursor：“C 盘满了，哪些能删？”
AI 看到的分类和建议与你在窗口里看到的相同，也能在窗口里把它说的文件指给你看。

点窗口右上角的 **AI 接入**，复制已经填好路径的配置即可。以 Claude Code 为例：

```bash
claude mcp add --scope user diskmap -- /path/to/DiskMap mcp
```

<details>
<summary>提供给 AI 的十个工具</summary>

| 工具 | 作用 |
|---|---|
| `diskmap_status` | 扫描范围、进度，窗口是否已连接 |
| `diskmap_scan` | 扫描文件夹或整个磁盘 |
| `diskmap_summary` | 各类别的占用、最大的项目、可清理的空间 |
| `diskmap_list` | 一个文件夹里的内容，从大到小 |
| `diskmap_explain` | 某一项是什么、为什么这样分类、能不能删 |
| `diskmap_cleanup` | 可以清理的内容 |
| `diskmap_agents` | 各个 AI 工具留下的文件 |
| `diskmap_largest_files` | 最大的文件，可按类别筛选 |
| `diskmap_user_view` | 你在窗口里正在看的位置 |
| `diskmap_show` | 在窗口里跳到并标出某一项 |

</details>

另有一份[技能包](skills/diskmap/SKILL.md)，教 AI 怎样分析和给出清理建议。
Claude Code 用户把 `skills/diskmap/` 复制到 `~/.claude/skills/` 即可，其他平台可下载发布页的 `diskmap-skill.zip`。
[各客户端的接入方法](skills/diskmap/references/setup.md)

## 命令行

每个安装包都附带 `diskmap-cli`，适合脚本和没有桌面的服务器。

```bash
diskmap-cli analyze ~ -o report.md     # 生成分析报告，加 --json 输出 JSON
diskmap-cli serve /data --no-open      # 用浏览器查看，打印访问链接
```

## 从源码构建

需要 Rust 1.92 或更新版本，以及 [Tauri 2 的系统依赖](https://v2.tauri.app/start/prerequisites/)。

```bash
cargo build --release -p diskmap-cli -p diskmap-desktop
./target/release/DiskMap
```

提交前运行 `cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 和 `cargo test --workspace`。
修改界面时，`cargo run --release -p diskmap-core --features server --example demo` 会打开一个虚构的磁盘，
本页的图片都来自它，不含任何真实数据。Python 写的 1.3 版保留在 [legacy/](legacy)。

## 许可证

[MIT](LICENSE)
