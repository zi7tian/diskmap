<div align="center">

<img src="assets/icons/diskmap-512.png" width="92" alt="">

# DiskMap

**See where your disk space went, what is safe to delete, and what AI agents left behind.**

[![Release](https://img.shields.io/github/v/release/zi7tian/diskmap?color=1e87eb)](https://github.com/zi7tian/diskmap/releases/latest)
[![License](https://img.shields.io/badge/license-MIT-33b370)](LICENSE)
[![M8ven Score](https://m8ven.ai/badge/mcp/zi7tian-diskmap-skegpy?v=9d90e81ee3f93a0163de63adb6e3c0b5)](https://m8ven.ai/mcp/zi7tian-diskmap-skegpy?s=readme)

[Download](#download) | [Connect an AI](#let-an-ai-help) | [Changelog](CHANGELOG.md) | [中文](README.md)

<img src="assets/screenshots/demo-en.webp" width="100%" alt="DiskMap demo: highlighting the files of AI agents, expanding Claude Code, opening a user folder and switching themes">

</div>

Bigger boxes take more space, and a box inside a box is a folder inside a folder. Double-click to go in,
right-click to go back. DiskMap runs on Windows, macOS and Linux, in English and Chinese.
**It only reads the disk and never deletes or changes a file.**

## Colors tell you what can go

| | Category | What is inside | Can it be deleted? |
|---|---|---|---|
| <img src="assets/colors/core.svg" width="14"> | System core | Kernel, drivers, boot files, hibernation file | Leave it alone |
| <img src="assets/colors/running.svg" width="14"> | In use | Running programs and the files they have open | Close the program first |
| <img src="assets/colors/system.svg" width="14"> | System files | System components, installed software and games | Uninstall it instead |
| <img src="assets/colors/config.svg" width="14"> | Settings | Settings, keys, sign-in credentials | Only when no longer needed |
| <img src="assets/colors/user.svg" width="14"> | Personal files | Documents, photos, videos, projects | Up to you |
| <img src="assets/colors/cache.svg" width="14"> | Cache / temp | Caches, logs, trash, update leftovers | Usually safe |
| <img src="assets/colors/agent.svg" width="14"> | AI agents | Conversations, memory, working copies, local models | Only when no longer needed |
| <img src="assets/colors/other.svg" width="14"> | App data / other | Databases and saved data of your apps | Manage it in the app |

Click a box to see why it is in that category, which app owns it, which program is using it and what to do about it.
Anything doubtful is not shown as green: backups, logs in personal folders and cache folders that also hold models
come with a note to look inside first.

<details>
<summary>What each color covers on each system</summary>

| Category | Windows | macOS | Linux |
|---|---|---|---|
| System core | Drivers, registry, hibernation file, restore points | `/System`, virtual memory | `/boot`, kernel modules, firmware |
| In use | Running programs, DLLs, mapped files, page file | Programs and open files | Programs and open files, swap files |
| System files | `C:\Windows`, Program Files, Steam games | `/Applications`, Homebrew | Files installed by pacman, dpkg or rpm |
| Settings | `.ssh`, `NTUSER.DAT` | `~/Library/Preferences` | `/etc`, `~/.config` |
| Personal files | Documents, Downloads, OneDrive, files on other drives | Documents, iCloud Drive | Files in the home folder |
| Cache / temp | Temp, update caches, `Windows.old` | `~/Library/Caches`, Trash | `~/.cache`, `/var/cache` |
| AI agents | `.claude`, `.codex`, Cursor in `AppData`, and more | The same, in the home folder and `~/Library` | The same, in the home folder and `~/.config` |
| App data / other | AppData, ProgramData | `~/Library/Application Support` | `/var/lib`, `~/.local/state` |

</details>

## How much space do AI agents take?

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/agents-en-dark.webp">
  <img src="assets/screenshots/agents-en-light.webp" width="320" align="right" alt="Left by AI agents: Ollama 24.4 GB, Cursor 18.9 GB, Claude Code 12.5 GB with a temporary workspace that can be cleaned">
</picture>

AI coding tools leave files in many places: conversations in the home folder, workspaces in Temp, chat databases
deep inside AppData. They all look like ordinary caches. DiskMap recognizes more than 40 tools, adds them up per tool
and splits the total by purpose:

- **Safe to clean:** caches, logs and the workspaces of finished tasks.
- **Look first:** conversations, memory, skills and working copies. They cannot be recovered, and working copies may
  hold uncommitted changes.
- **Can be downloaded again:** models from Ollama, LM Studio, Hugging Face and others.

Folders marked ✦ on the map belong to them. Recognized tools include Claude Code, Codex, Cursor, GitHub Copilot,
Gemini CLI, Windsurf, Trae, Kiro, Cline, OpenCode, Qwen Code, Kimi Code and ComfyUI.

<br clear="right">

## Seven themes

<img src="assets/screenshots/themes-en.webp" width="100%" alt="One disk map in seven themes: Paper, Sakura, Terrain, Blueprint, Midnight, Ink and Neon">

DiskMap follows the light or dark mode of your system until you pick a theme from the palette in the top right corner.
A theme never changes what a color means, and the eight colors of every theme were checked to stay distinguishable
with red-green color blindness. Animations can be turned off.

## Download

Get the file for your system from the **[latest release](https://github.com/zi7tian/diskmap/releases/latest)**.

| System | File | Notes |
|---|---|---|
| Windows 10/11 | `…-windows-x64-setup.exe` | Installer, no administrator rights needed |
| | `…-windows-x64-portable.zip` | Portable: extract it and open `DiskMap.exe` |
| macOS 11+ | `…-macos-arm64.dmg` | Apple silicon |
| | `…-macos-x64.dmg` | Intel |
| Linux | `…-linux-x64.deb` | Debian, Ubuntu: `sudo apt install ./file` |
| | `…-linux-x64.rpm` | Fedora: `sudo dnf install ./file` |
| | `…-linux-x64.AppImage` | Make it executable, then open it |
| | `…-linux-x64.tar.gz` | Extract it and run `./DiskMap` |

<details>
<summary>Opening it for the first time</summary>

- **Windows** may say it protected your PC: choose “More info”, then “Run anyway”. The window needs WebView2, which
  Windows 11 already includes.
- **macOS** builds are not notarized by Apple: choose “Open Anyway” in System Settings → Privacy & Security.
  The interface has not been fully tried on a real Mac yet, so reports are welcome.
- **Linux** needs glibc 2.35 or newer. The AppImage needs FUSE 2; without it, run it with
  `--appimage-extract-and-run`. The tar.gz needs WebKitGTK 4.1: `libwebkit2gtk-4.1-0` on Debian and Ubuntu,
  `webkit2gtk4.1` on Fedora, `webkit2gtk-4.1` on Arch.
- When run as administrator on Windows, scanning a whole NTFS drive reads its file table (MFT) directly. This is
  faster and includes protected folders.
- If you installed 2.0 from the MSI, uninstall it in Settings → Apps before installing this version. Your settings and
  saved scans are kept.

</details>

## Let an AI help

DiskMap includes an MCP server. Once connected, you can ask Claude, Codex or Cursor “My disk is full, what can I
delete?” The AI sees the same categories and advice as you do, and can point at files in the DiskMap window.

Click **AI access** in the top right corner and copy the configuration, which already contains the right path.
For Claude Code:

```bash
claude mcp add --scope user diskmap -- /path/to/DiskMap mcp
```

<details>
<summary>The ten tools offered to the AI</summary>

| Tool | What it does |
|---|---|
| `diskmap_status` | Scan scope and progress, and whether a window is connected |
| `diskmap_scan` | Scan a folder or a whole disk |
| `diskmap_summary` | Space per category, the largest items and what can be cleaned |
| `diskmap_list` | The contents of a folder, largest first |
| `diskmap_explain` | What an item is, why it has its category and whether it can go |
| `diskmap_cleanup` | What can be cleaned |
| `diskmap_agents` | Files left behind by each AI tool |
| `diskmap_largest_files` | The largest files, optionally of one category |
| `diskmap_user_view` | What you are looking at in the window |
| `diskmap_show` | Go to an item in the window and mark it |

</details>

A [skill](skills/diskmap/SKILL.md) teaches the AI how to analyze a disk and suggest a cleanup. For Claude Code, copy
`skills/diskmap/` into `~/.claude/skills/`; for other platforms, download `diskmap-skill.zip` from the release.
[Setup for each client](skills/diskmap/references/setup.md)

## Command line

Every package includes `diskmap-cli`, for scripts and for servers without a desktop.

```bash
diskmap-cli analyze ~ -o report.md     # write a report; add --json for JSON
diskmap-cli serve /data --no-open      # view it in a browser; prints the link
```

## Build from source

You need Rust 1.92 or newer and the [system dependencies of Tauri 2](https://v2.tauri.app/start/prerequisites/).

```bash
cargo build --release -p diskmap-cli -p diskmap-desktop
./target/release/DiskMap
```

Before submitting a change, run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and
`cargo test --workspace`. When working on the interface,
`cargo run --release -p diskmap-core --features server --example demo` opens a made-up disk. All images on this page
come from it and contain no real data. Version 1.3, written in Python, is kept in [legacy/](legacy).

## License

[MIT](LICENSE)
