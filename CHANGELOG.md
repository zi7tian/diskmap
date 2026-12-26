# 更新记录

## 2.1.0

### 认得出 AI 助手留下的文件

- 新增粉色的“AI 助手”类别，地图上用 ✦ 标出。能识别 Claude Code、Codex、Cursor 等 40 多种工具，已经停止服务的工具会注明。
- 右侧新增“AI 助手留下的文件”：按工具合计，展开后分成对话记录、记忆、工作副本、模型、缓存等，可以直接跳到所在位置，并标明哪些能清理。
- 新增 MCP 工具 `diskmap_agents`，命令行报告也多了这一节。

### 分类更细，也更谨慎

- 系统盘以外的磁盘不再整盘显示为“其他”，会区分个人文件、程序、游戏、缓存和系统文件夹。
- 认识更多应用缓存、日志、设置文件和构建缓存，包括 Rust 的编译目录；详情里会显示文件类型和所属程序。
- 不再把可能是唯一一份的内容说成可以清理：备份文件、个人文件夹里的日志、盘根目录的 Temp、`Windows.old` 里的个人文件、浏览器数据库的 `.log` 文件。
- 以前版本保存的扫描结果，打开时会按新规则重新分类，不用重新扫描。
- 缓存文件夹里混有模型、设置等内容时，不再建议整个删除，可清理的空间也只计算真正的缓存。

### 界面

- 七套主题：素白、墨黑、深海、樱、山野、蓝图、霓虹，默认跟随系统。颜色含义不变，红绿色觉异常的用户也能分清。
- 进出文件夹时镜头推拉，扫描时方框逐渐长大。可以关闭动画，也会遵从系统的“减少动态效果”设置。
- 重新整理了顶栏、图例、详情和欢迎页，窄窗口里也能正常使用。

### 下载

- Linux 新增 rpm 安装包。
- Windows 不再提供 MSI。用 2.0 的 MSI 安装过的，请先在“设置 → 应用”里卸载，再安装新版；设置和保存的扫描结果会保留。
- 命令行程序 `diskmap-cli` 已包含在每个安装包里，不再单独发布。

### 其他

- 更新了全部依赖。原先有 6 个依赖库被安全公告提到，更新后没有了。
- 从源码构建需要 Rust 1.92 或更新版本。

---

**English summary.** DiskMap now recognizes the files left behind by more than 40 AI tools, such as Claude Code, Codex and Cursor, marks them in pink and shows how much each tool takes and what can be cleaned. Drives other than the system drive are no longer shown as one grey block. Backups, logs in personal folders and mixed cache folders are no longer suggested for cleanup. There are seven themes and new animations, both of which can be changed or turned off. Linux gets an rpm package; the MSI and the separate CLI archives are gone, since every package includes `diskmap-cli`.

## 2.0.0

- 用 Rust 和 Tauri 2 重写，扫描更快、占用内存更少，Windows 上可以直接读取 NTFS 文件表。
- 可以按名字搜索全部文件，扫描结果会自动保存，下次直接打开。

## 1.3.0

- 界面和输出支持英文。

## 1.2.0

- 新增 MCP 服务和命令行分析报告，窗口与 AI 可以双向联动。

## 1.1.0

- 首个公开版本，支持 Windows、macOS 和 Linux。
