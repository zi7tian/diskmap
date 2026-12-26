//! 按名字识别的通用规则（2.1 新增）：各盘根目录、开发工具目录、应用数据里的缓存和零碎文件。
//!
//! 旧版只认系统盘上的固定路径，其他盘和 AppData 里的大量内容都落到“其他”。这里补上这部分，原则是
//! 宁可少认也不误认：只有删掉能重新生成的内容才归为缓存。`node_modules`、虚拟环境这类可以重建但可能属于
//! 某个程序的目录，保留原来的类别，只在原因里说明它是什么。

use crate::i18n::Text;
use crate::model::Category;

/// 名字规则在哪里生效。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum When {
    /// 系统目录、已安装程序和缓存以外的任何位置。
    Open,
    /// 同上，但只在应用数据（`Other`）里。
    AppData,
    /// 已安装程序里也生效，例如 Program Files 里的 Steam 库。
    Installed,
}

/// 名字、归入的类别（`None` 表示沿用上级目录的类别）、原因、生效范围。
pub(super) type NameRule = (&'static str, Option<Category>, Text, When);

const fn open(
    name: &'static str,
    category: Category,
    zh: &'static str,
    en: &'static str,
) -> NameRule {
    (name, Some(category), Text::new(zh, en), When::Open)
}

const fn cache(name: &'static str, zh: &'static str, en: &'static str) -> NameRule {
    open(name, Category::Cache, zh, en)
}

/// 可以重新生成的构建缓存，各工具都用这个说明。
const fn build(name: &'static str) -> NameRule {
    cache(
        name,
        "开发工具的构建缓存（可以重新生成）",
        "Build cache of a development tool (recreated as needed)",
    )
}

/// 保留上级类别，只说明它是什么。
const fn keep(name: &'static str, zh: &'static str, en: &'static str) -> NameRule {
    (name, None, Text::new(zh, en), When::Open)
}

/// 应用数据里的日志、崩溃报告和浏览器内核缓存。
const fn app(name: &'static str) -> NameRule {
    (
        name,
        Some(Category::Cache),
        Text::new(
            "应用的缓存、日志或崩溃报告",
            "Caches, logs or crash reports of an app",
        ),
        When::AppData,
    )
}

const RECOVERED: (&str, &str) = (
    "磁盘检查找回的碎片（确认没有文件丢失再删）",
    "Fragments recovered by a disk check (delete them once no file is missing)",
);

const GIT: (&str, &str) = (
    "Git 仓库的版本历史（删除后无法找回以前的版本）",
    "Git version history (deleting it loses earlier versions)",
);
const VENV: (&str, &str) = (
    "Python 虚拟环境（项目的可以按依赖清单重建）",
    "Python virtual environment (a project's can be rebuilt from its requirements)",
);

/// 版本库的管理目录。里面不再按名字猜：`.git/logs` 是版本历史，不是日志缓存。
pub(super) const REPOSITORIES: [&str; 3] = [".git", ".svn", ".hg"];

pub(super) const DIR_NAMES: &[NameRule] = &[
    // 回收站和文件系统自用的目录，每个盘都有一份
    cache("$RECYCLE.BIN", "回收站", "Recycle Bin"),
    cache(".Trashes", "废纸篓", "Trash"),
    open("found.000", Category::Other, RECOVERED.0, RECOVERED.1),
    open("found.001", Category::Other, RECOVERED.0, RECOVERED.1),
    open(
        "System Volume Information",
        Category::Core,
        "系统还原点与卷信息",
        "System restore points and volume information",
    ),
    open(
        ".Spotlight-V100",
        Category::System,
        "macOS 的搜索索引",
        "macOS search index",
    ),
    open(
        ".fseventsd",
        Category::System,
        "macOS 的文件变动记录",
        "macOS file change log",
    ),
    open(
        ".DocumentRevisions-V100",
        Category::System,
        "macOS 保存的文稿版本",
        "Document versions kept by macOS",
    ),
    cache(".TemporaryItems", "临时文件", "Temporary files"),
    // 游戏平台
    (
        "steamapps",
        Some(Category::System),
        STEAM_LIBRARY,
        When::Installed,
    ),
    keep(REPOSITORIES[0], GIT.0, GIT.1),
    keep(
        REPOSITORIES[1],
        "SVN 工作副本的管理数据",
        "Subversion working copy data",
    ),
    keep(
        REPOSITORIES[2],
        "Mercurial 仓库的版本历史",
        "Mercurial version history",
    ),
    // 可以重建，但可能属于某个程序，所以不当作缓存
    keep(
        "node_modules",
        "npm 依赖包（项目里的可以用 npm install 恢复）",
        "npm packages (in a project, npm install restores them)",
    ),
    keep(".venv", VENV.0, VENV.1),
    keep("venv", VENV.0, VENV.1),
    keep(
        ".ipynb_checkpoints",
        "Jupyter 的检查点（每个笔记本上次保存的副本）",
        "Jupyter checkpoints (a copy of each notebook as last saved)",
    ),
    // 浏览器的 Service Worker 目录，只有 SITE_CACHES 里的子目录是缓存，注册信息在 Database 里
    ("Service Worker", None, SITE_DATA, When::Open),
    open(
        ".vscode",
        Category::Config,
        "编辑器的项目设置",
        "Editor settings of a project",
    ),
    open(
        ".idea",
        Category::Config,
        "编辑器的项目设置",
        "Editor settings of a project",
    ),
    // 构建缓存
    build(".angular"),
    build(".dart_tool"),
    build(".hypothesis"),
    build(".nox"),
    build(".nyc_output"),
    build(".parcel-cache"),
    build(".pytype"),
    build(".sass-cache"),
    build(".swc"),
    build(".tox"),
    build(".turbo"),
    build(".vite"),
    build(".vs"),
    build(".zig-cache"),
    build("zig-cache"),
    build("CMakeFiles"),
    cache(
        ".godot",
        "Godot 的资源导入缓存（重新打开项目会生成）",
        "Godot import cache (recreated when the project is opened)",
    ),
    cache(
        "DerivedDataCache",
        "Unreal Engine 的派生数据缓存",
        "Unreal Engine derived data cache",
    ),
    // 应用数据里的缓存
    app("Application Cache"),
    app("CacheStorage"),
    app("Cache_Data"),
    app("CachedExtensions"),
    app("CachedImages"),
    app("CachedProfilesData"),
    app("Crash Reports"),
    app("CrashReports"),
    app("Crashpad"),
    app("CryptnetUrlCache"),
    app("DXCache"),
    app("DawnWebGPUCache"),
    app("DxcCache"),
    app("GLCache"),
    app("GPUPersistentCache"),
    app("Logs"),
    app("Media Cache"),
    app("Media Cache Files"),
    app("OptixCache"),
    app("ScriptCache"),
    app("TempState"),
    app("VkCache"),
    app("_cache"),
    app("cache2"),
    app("cef_cache"),
    app("component_crx_cache"),
    app("crashes"),
    app("extensions_crx_cache"),
    app("htmlcache"),
    app("log"),
    app("logs"),
    app("startupCache"),
    app("webcache"),
];

/// 容器镜像和数据：里面是各镜像自己的文件系统，不能按名字当成本机的缓存或日志。`~/` 开头的在主目录下。
pub(super) const CONTAINERS: &[&str] = &[
    "/var/lib/containerd",
    "/var/lib/containers",
    "/var/lib/docker",
    "~/.local/share/containers",
    "~/.local/share/docker",
    "~/AppData/Local/Docker",
    "~/Library/Containers/com.docker.docker",
];
pub(super) const CONTAINER_REASON: Text = Text::new(
    "容器镜像和数据（用 docker system prune 等命令清理，不要手动删除）",
    "Container images and data (clean with docker system prune or similar, not by hand)",
);

/// `steamapps` 的说明。子项要换成 [`STEAM`] 里的说明，游戏自己目录里的 `temp` 才不会被当成 Steam 的缓存。
pub(super) const STEAM_LIBRARY: Text = Text::new(
    "Steam 游戏库（在 Steam 里管理）",
    "Steam library (manage it in Steam)",
);
pub(super) const STEAM: &[Place] = &[
    at(
        "common",
        Category::System,
        "Steam 安装的游戏（在 Steam 里卸载）",
        "Games installed by Steam (uninstall them in Steam)",
    ),
    at(
        "workshop",
        Category::System,
        "Steam 创意工坊内容（在 Steam 里取消订阅）",
        "Steam Workshop content (unsubscribe in Steam)",
    ),
    at(
        "downloading",
        Category::Cache,
        "Steam 正在下载或没有下完的内容",
        "Steam downloads in progress",
    ),
    at(
        "shadercache",
        Category::Cache,
        "Steam 的着色器缓存",
        "Steam shader cache",
    ),
    at(
        "temp",
        Category::Cache,
        "Steam 的临时文件",
        "Steam temporary files",
    ),
];

/// `Service Worker` 的说明和里面的缓存。这些名字太普通，在别处不认。
pub(super) const SITE_DATA: Text = Text::new("网站的离线数据", "Offline data of websites");
pub(super) const SITE_CACHES: &[Place] = &[
    at("CacheStorage", Category::Cache, SITE.0, SITE.1),
    at("ScriptCache", Category::Cache, SITE.0, SITE.1),
];
const SITE: (&str, &str) = (
    "网站的离线缓存（再次打开网站时重新下载）",
    "Offline cache of websites (downloaded again when they are opened)",
);

/// cargo 在编译目录里写下的文件，两个都在才算。
pub(super) const CARGO_OUTPUT: [&str; 2] = [".rustc_info.json", "CACHEDIR.TAG"];

type Place = (&'static str, Category, Text);

const fn at(name: &'static str, category: Category, zh: &'static str, en: &'static str) -> Place {
    (name, category, Text::new(zh, en))
}

const UNPACKED: (&str, &str) = (
    "驱动或软件安装包解压后留下的文件",
    "Files left by unpacked driver or software installers",
);
const UPGRADE: (&str, &str) = ("系统升级临时文件", "Windows upgrade temporary files");
const TEMP: (&str, &str) = ("临时文件", "Temporary files");
/// 和系统的临时目录不同，盘根目录的 `Temp` 是用户或某个程序自己建的，常被直接当作工作目录。
const WORK: (&str, &str) = (
    "盘根目录的临时文件夹（可能是某个程序的工作目录，先看里面有没有要留的文件）",
    "Temporary folder at the drive root (may be a working folder; check it for files to keep)",
);
const GAMES: (&str, &str) = (
    "游戏平台安装的游戏（在对应平台里卸载）",
    "Installed games (uninstall them in the game launcher)",
);
const OTHER_WINDOWS: (&str, &str) = (
    "这个盘上的另一个 Windows 系统",
    "Another Windows installation on this drive",
);

/// Windows 各盘根目录下的常见目录和文件。系统盘自己的固定规则优先于这里。
pub(super) const DRIVE_ROOT: &[Place] = &[
    at("$WinREAgent", Category::Cache, UPGRADE.0, UPGRADE.1),
    at(
        "Config.Msi",
        Category::System,
        "安装程序的回滚文件（由系统自己清理）",
        "Rollback files of program installers (removed by the system itself)",
    ),
    at("Epic Games", Category::System, GAMES.0, GAMES.1),
    at("GOG Games", Category::System, GAMES.0, GAMES.1),
    at(
        "MSOCache",
        Category::System,
        "Office 的本地安装源（修复 Office 时需要）",
        "Local Office installation source (needed to repair Office)",
    ),
    at("OneDriveTemp", Category::Cache, TEMP.0, TEMP.1),
    at(
        "Program Files",
        Category::System,
        OTHER_WINDOWS.0,
        OTHER_WINDOWS.1,
    ),
    at(
        "Program Files (x86)",
        Category::System,
        OTHER_WINDOWS.0,
        OTHER_WINDOWS.1,
    ),
    at(
        "Recovery",
        Category::Core,
        "Windows 恢复环境",
        "Windows Recovery Environment",
    ),
    at("Riot Games", Category::System, GAMES.0, GAMES.1),
    at("Temp", Category::User, WORK.0, WORK.1),
    at(
        "WUDownloadCache",
        Category::Cache,
        "Windows 更新下载缓存",
        "Windows Update download cache",
    ),
    at(
        "Windows",
        Category::System,
        OTHER_WINDOWS.0,
        OTHER_WINDOWS.1,
    ),
    at(
        "WindowsApps",
        Category::System,
        "应用商店安装的应用",
        "Apps installed by the Microsoft Store",
    ),
    at(
        "WpSystem",
        Category::System,
        "应用商店应用的数据",
        "Data of Microsoft Store apps",
    ),
    at("XboxGames", Category::System, GAMES.0, GAMES.1),
    at(
        "hiberfil.sys",
        Category::Core,
        "休眠文件",
        "Hibernation file",
    ),
    at("msdownld.tmp", Category::Cache, TEMP.0, TEMP.1),
    at(
        "pagefile.sys",
        Category::Core,
        "虚拟内存页面文件",
        "Virtual memory page file",
    ),
    at(
        "swapfile.sys",
        Category::Core,
        "虚拟内存交换文件",
        "Virtual memory swap file",
    ),
    at("tmp", Category::User, WORK.0, WORK.1),
];

/// 习惯装在磁盘根目录、又不一定在系统里登记安装位置的软件。
pub(super) const INSTALLED_AT_ROOT: &[&str] = &[
    "Anaconda3",
    "Keil_v5",
    "MinGW",
    "Miniconda3",
    "Qt",
    "SIMULIA",
    "Strawberry",
    "Xilinx",
    "cygwin",
    "cygwin64",
    "laragon",
    "miniforge3",
    "msys32",
    "msys64",
    "phpstudy_pro",
    "texlive",
    "wamp64",
    "xampp",
];
pub(super) const INSTALLED_AT_ROOT_REASON: Text = Text::new(
    "安装在磁盘根目录的软件（用它自己的卸载程序移除）",
    "Software installed at the drive root (remove it with its own uninstaller)",
);

/// 只会由安装程序留在系统盘根目录的内容。其他盘上的同名文件夹可能是用户自己收集的，不套用。
pub(super) const SYSTEM_DRIVE_ROOT: &[Place] = &[
    at("$GetCurrent", Category::Cache, UPGRADE.0, UPGRADE.1),
    at("AMD", Category::Cache, UNPACKED.0, UNPACKED.1),
    at("Autodesk", Category::Cache, UNPACKED.0, UNPACKED.1),
    at("DRIVERS", Category::Cache, UNPACKED.0, UNPACKED.1),
    at(
        "ESD",
        Category::Cache,
        "下载的 Windows 安装文件",
        "Downloaded Windows installation files",
    ),
    at("Intel", Category::Cache, UNPACKED.0, UNPACKED.1),
    at("NVIDIA", Category::Cache, UNPACKED.0, UNPACKED.1),
    at("adobeTemp", Category::Cache, TEMP.0, TEMP.1),
    at(
        "inetpub",
        Category::System,
        "IIS 网站目录（Windows 更新会用到，不要删除）",
        "IIS web folder (used by Windows Update, do not delete)",
    ),
];

/// 任何位置都认得的零碎文件。
pub(super) const FILE_NAMES: &[Place] = &[
    at(
        "desktop.ini",
        Category::Config,
        "文件夹的显示设置",
        "Folder display settings",
    ),
    at(
        ".DS_Store",
        Category::Config,
        "访达的文件夹显示设置",
        "Finder folder display settings",
    ),
    at(
        "Thumbs.db",
        Category::Cache,
        "缩略图缓存",
        "Thumbnail cache",
    ),
    at(
        "ehthumbs.db",
        Category::Cache,
        "缩略图缓存",
        "Thumbnail cache",
    ),
    at(
        ".eslintcache",
        Category::Cache,
        "开发工具的构建缓存（可以重新生成）",
        "Build cache of a development tool (recreated as needed)",
    ),
    at(
        ".stylelintcache",
        Category::Cache,
        "开发工具的构建缓存（可以重新生成）",
        "Build cache of a development tool (recreated as needed)",
    ),
];

/// 没下完的文件，在任何位置都可以清理。
pub(super) const PARTIAL_EXTS: &[&str] = &[
    "aria2",
    "crdownload",
    "downloading",
    "opdownload",
    "part",
    "partial",
];

/// 应用数据里明确是设置的文件。只看扩展名和几个固定名字，不读内容。
pub(super) const CONFIG_EXTS: &[&str] = &[
    "cfg",
    "conf",
    "config",
    "ini",
    "plist",
    "properties",
    "reg",
    "toml",
];
pub(super) const CONFIG_NAMES: &[&str] = &[
    "config.json",
    "config.yaml",
    "config.yml",
    "local state",
    "preferences",
    "preferences.json",
    "secure preferences",
    "settings.json",
    "settings.xml",
    "settings.yaml",
];

/// 应用数据下按厂商分组的目录：说明里再带上下一级名字才知道是哪个程序。
pub(super) const VENDORS: &[&str] = &[
    "Adobe",
    "Apple",
    "Autodesk",
    "BraveSoftware",
    "Google",
    "JetBrains",
    "Microsoft",
    "Mozilla",
    "NVIDIA",
    "NVIDIA Corporation",
    "Packages",
    "Programs",
    "Tencent",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_lists_are_lowercase_and_sorted() {
        for list in [PARTIAL_EXTS, CONFIG_EXTS, CONFIG_NAMES] {
            assert!(list.is_sorted(), "{list:?}");
            assert!(list.iter().all(|s| *s == s.to_ascii_lowercase()));
        }
    }

    #[test]
    fn texts_have_english_and_names_are_unique() {
        let chinese = |text: &Text| text.en.chars().any(|c| ('一'..='鿿').contains(&c));
        let mut names = std::collections::HashSet::new();
        for (name, _, text, _) in DIR_NAMES {
            assert!(names.insert(*name), "{name}");
            assert!(!text.en.is_empty() && !chinese(text), "{name}");
        }
        for (name, _, text) in DRIVE_ROOT.iter().chain(SYSTEM_DRIVE_ROOT).chain(FILE_NAMES) {
            assert!(!text.en.is_empty() && !chinese(text), "{name}");
        }
    }
}
