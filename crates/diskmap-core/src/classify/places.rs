//! 2.1 新增的固定位置：开发工具的下载缓存、按用户安装的程序、系统自带的错误报告等。
//!
//! 和 [`super::rules`] 里逐项对应旧版的规则分开放，两边用同一套精确路径匹配；同一路径以这里为准。

use super::agents::applies;
use crate::i18n::Text;
use crate::model::Category::{self, Cache, Config, Other, System, User};
use crate::platform::Os;

const W: u8 = 1;
const M: u8 = 2;
const L: u8 = 4;
const UNIX: u8 = M | L;
const ANY: u8 = W | M | L;

type Rule = (u8, &'static str, Category, Text);

const fn at(
    systems: u8,
    path: &'static str,
    category: Category,
    zh: &'static str,
    en: &'static str,
) -> Rule {
    (systems, path, category, Text::new(zh, en))
}

/// 适用于指定系统的规则。
pub(super) fn on(
    rules: &'static [Rule],
    os: Os,
) -> impl Iterator<Item = (&'static str, Category, &'static Text)> {
    rules
        .iter()
        .filter(move |(systems, ..)| applies(*systems, os))
        .map(|(_, path, category, text)| (*path, *category, text))
}

/// 绝对路径；Windows 的 `{SR}`、`{PD}` 等由调用方替换。
pub(super) const SYSTEM: &[Rule] = &[
    at(
        W,
        "{PD}\\NVIDIA Corporation\\NVIDIA App\\UpdateFramework\\ota-artifacts",
        Cache,
        "NVIDIA App 下载的驱动和更新包",
        "Drivers and updates downloaded by the NVIDIA App",
    ),
    at(
        L,
        "/nix/store",
        System,
        "Nix 安装的软件（用 nix-collect-garbage 清理）",
        "Software installed by Nix (clean with nix-collect-garbage)",
    ),
    at(L, "/snap", System, "Snap 应用", "Snap apps"),
    at(L, "/var/crash", Cache, "程序崩溃转储", "Crash dumps"),
    at(
        L,
        "/var/lib/apt/lists",
        Cache,
        "apt 的软件源索引（apt update 会重新下载）",
        "apt package lists (apt update downloads them again)",
    ),
    at(
        W,
        "{PD}\\Microsoft\\Windows\\WER",
        Cache,
        "Windows 错误报告",
        "Windows error reports",
    ),
    at(
        W,
        "{PD}\\Microsoft\\Search",
        System,
        "Windows 搜索索引",
        "Windows search index",
    ),
    at(
        W,
        "{PD}\\NVIDIA Corporation\\Downloader",
        Cache,
        "NVIDIA 下载的驱动安装包",
        "Driver installers downloaded by NVIDIA",
    ),
    at(
        W,
        "{PD}\\chocolatey",
        System,
        "Chocolatey 安装的软件",
        "Software installed by Chocolatey",
    ),
];

/// 主目录下的相对路径，用 `/` 分隔。
pub(super) const HOME: &[Rule] = &[
    at(
        W,
        "AppData/Local/DiskMap",
        Other,
        "DiskMap 保存的扫描结果（在欢迎页里删除）",
        "Scan results saved by DiskMap (delete them on its welcome page)",
    ),
    at(
        W,
        "AppData/Local/Microsoft/OneDrive",
        System,
        "OneDrive 的程序文件",
        "OneDrive program files",
    ),
    at(
        W,
        "AppData/Local/Microsoft/OneDrive/settings",
        Config,
        "OneDrive 的账户设置和同步状态",
        "OneDrive account settings and sync state",
    ),
    at(
        W,
        "AppData/Local/Microsoft/Windows/Fonts",
        System,
        "安装给当前用户的字体（在「设置 → 个性化 → 字体」里卸载）",
        "Fonts installed for the current user (uninstall in Settings → Personalization → Fonts)",
    ),
    at(
        W,
        "AppData/Roaming/.minecraft",
        User,
        "Minecraft 的游戏文件和存档",
        "Minecraft game files and saves",
    ),
    at(
        M,
        "Library/Application Support/minecraft",
        User,
        "Minecraft 的游戏文件和存档",
        "Minecraft game files and saves",
    ),
    at(
        L,
        ".minecraft",
        User,
        "Minecraft 的游戏文件和存档",
        "Minecraft game files and saves",
    ),
    at(
        M,
        "Library/Fonts",
        System,
        "安装给当前用户的字体（在「字体册」里移除）",
        "Fonts installed for the current user (remove in Font Book)",
    ),
    at(
        L,
        ".local/share/fonts",
        System,
        "安装给当前用户的字体",
        "Fonts installed for the current user",
    ),
    // 三个系统都有的开发工具
    at(
        ANY,
        ".android/avd",
        Other,
        "安卓模拟器的虚拟设备",
        "Android emulator devices",
    ),
    at(
        ANY,
        ".android/cache",
        Cache,
        "Android SDK 下载缓存",
        "Android SDK download cache",
    ),
    at(
        ANY,
        ".aws",
        Config,
        "AWS 的设置和登录凭据",
        "AWS settings and credentials",
    ),
    at(
        ANY,
        ".azure",
        Config,
        "Azure 的设置和登录凭据",
        "Azure settings and credentials",
    ),
    at(
        ANY,
        ".bun/install/cache",
        Cache,
        "Bun 依赖缓存",
        "Bun package cache",
    ),
    at(
        ANY,
        ".cargo/bin",
        Other,
        "Cargo 安装的程序",
        "Programs installed by Cargo",
    ),
    at(
        ANY,
        ".cargo/git",
        Cache,
        "Cargo 依赖下载缓存",
        "Cargo download cache",
    ),
    at(
        ANY,
        ".ccache",
        Cache,
        "ccache 编译缓存",
        "ccache compiler cache",
    ),
    at(
        ANY,
        ".conda/pkgs",
        Cache,
        "conda 下载的包（用 conda clean 清理）",
        "Packages downloaded by conda (clean with conda clean)",
    ),
    at(ANY, ".docker", Config, "Docker 的设置", "Docker settings"),
    at(
        ANY,
        ".gradle/daemon",
        Cache,
        "Gradle 的运行日志",
        "Gradle daemon logs",
    ),
    at(
        ANY,
        ".gradle/wrapper/dists",
        Cache,
        "Gradle 下载的发行包",
        "Gradle distributions",
    ),
    at(
        ANY,
        ".ivy2/cache",
        Cache,
        "Ivy 依赖缓存",
        "Ivy package cache",
    ),
    at(
        ANY,
        ".kube",
        Config,
        "Kubernetes 的设置和登录凭据",
        "Kubernetes settings and credentials",
    ),
    at(
        ANY,
        ".node-gyp",
        Cache,
        "node-gyp 下载的头文件",
        "Headers downloaded by node-gyp",
    ),
    at(ANY, ".npm/_logs", Cache, "npm 日志", "npm logs"),
    at(
        ANY,
        ".npm/_npx",
        Cache,
        "npx 临时安装的包",
        "Packages installed on the fly by npx",
    ),
    at(
        ANY,
        ".pub-cache",
        Cache,
        "Dart 和 Flutter 的包缓存",
        "Dart and Flutter package cache",
    ),
    at(
        ANY,
        ".rustup/downloads",
        Cache,
        "rustup 下载缓存",
        "rustup download cache",
    ),
    at(
        ANY,
        ".rustup/tmp",
        Cache,
        "rustup 的临时文件",
        "rustup temporary files",
    ),
    at(
        ANY,
        ".rustup/toolchains",
        Other,
        "Rust 工具链（用 rustup 管理）",
        "Rust toolchains (manage them with rustup)",
    ),
    at(ANY, ".thumbnails", Cache, "缩略图缓存", "Thumbnail cache"),
    at(
        ANY,
        ".vscode",
        Other,
        "VS Code 的扩展和数据",
        "VS Code extensions and data",
    ),
    at(
        ANY,
        "anaconda3/pkgs",
        Cache,
        "conda 下载的包（用 conda clean 清理）",
        "Packages downloaded by conda (clean with conda clean)",
    ),
    at(
        ANY,
        "miniconda3/pkgs",
        Cache,
        "conda 下载的包（用 conda clean 清理）",
        "Packages downloaded by conda (clean with conda clean)",
    ),
    // Windows
    at(
        W,
        "AppData/Local/Microsoft/WinGet/Packages",
        System,
        "winget 安装的程序",
        "Programs installed by winget",
    ),
    at(
        W,
        "AppData/Local/Microsoft/Windows/Explorer",
        Cache,
        "缩略图和图标缓存",
        "Thumbnail and icon cache",
    ),
    at(
        W,
        "AppData/Local/Microsoft/Windows/WER",
        Cache,
        "Windows 错误报告",
        "Windows error reports",
    ),
    at(
        W,
        "AppData/Local/Microsoft/WindowsApps",
        System,
        "应用商店应用的启动入口",
        "Launchers of Microsoft Store apps",
    ),
    at(
        W,
        "AppData/Local/Package Cache",
        Other,
        "安装包缓存（卸载或修复程序时需要）",
        "Installer cache (needed to uninstall or repair programs)",
    ),
    at(
        W,
        "AppData/Local/Programs",
        System,
        "安装给当前用户的程序",
        "Programs installed for the current user",
    ),
    at(
        W,
        "AppData/Local/SquirrelTemp",
        Cache,
        "程序更新的临时文件",
        "Temporary files of program updates",
    ),
    at(
        W,
        "AppData/Local/go-build",
        Cache,
        "Go 编译缓存",
        "Go build cache",
    ),
    at(
        W,
        "AppData/Local/ms-playwright",
        Cache,
        "Playwright 下载的浏览器",
        "Browsers downloaded by Playwright",
    ),
    at(
        W,
        "AppData/Local/pnpm-cache",
        Cache,
        "pnpm 依赖缓存",
        "pnpm package cache",
    ),
    at(
        W,
        "AppData/Local/pnpm/store",
        Cache,
        "pnpm 依赖缓存",
        "pnpm package store",
    ),
    at(
        W,
        "AppData/Roaming/npm",
        Other,
        "npm 全局安装的程序",
        "Programs installed globally by npm",
    ),
    at(
        W,
        "scoop",
        System,
        "Scoop 安装的软件",
        "Software installed by Scoop",
    ),
    at(
        W,
        "scoop/cache",
        Cache,
        "Scoop 下载缓存",
        "Scoop download cache",
    ),
    at(
        W,
        "scoop/persist",
        Other,
        "Scoop 软件的用户数据",
        "User data of Scoop apps",
    ),
    // macOS
    at(
        M,
        "Library/Android/sdk",
        Other,
        "Android SDK",
        "Android SDK",
    ),
    at(
        M,
        "Library/Application Support/MobileSync/Backup",
        User,
        "iPhone 和 iPad 的本地备份",
        "Local iPhone and iPad backups",
    ),
    at(
        M,
        "Library/Developer/Xcode/Archives",
        User,
        "Xcode 归档（含已发布版本的符号文件）",
        "Xcode archives (including symbols of released versions)",
    ),
    at(
        M,
        ".cocoapods/repos",
        Cache,
        "CocoaPods 索引缓存",
        "CocoaPods index cache",
    ),
    // Linux
    at(
        L,
        ".local/share/flatpak",
        System,
        "Flatpak 应用与运行时",
        "Flatpak apps and runtimes",
    ),
    at(
        UNIX,
        ".local/share/pnpm/store",
        Cache,
        "pnpm 依赖缓存",
        "pnpm package store",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_bilingual_and_paths_unique() {
        for os in [Os::Windows, Os::Macos, Os::Linux] {
            for rules in [SYSTEM, HOME] {
                let mut seen = std::collections::HashSet::new();
                for (path, _, text) in on(rules, os) {
                    assert!(seen.insert(path), "{path}");
                    assert!(!text.en.is_empty(), "{path}");
                    assert!(
                        !text.en.chars().any(|c| ('一'..='鿿').contains(&c)),
                        "{path}"
                    );
                }
            }
        }
    }
}
