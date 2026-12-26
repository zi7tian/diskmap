use super::*;
use crate::i18n::Lang;

fn linux(home: &str) -> Classifier {
    let mut options = ClassifierOptions::for_os(Os::Linux);
    options.homes = Some(vec![home.into()]);
    Classifier::with_options(None, &[], options)
}

#[test]
fn classifier_and_context_are_shareable() {
    fn assert_traits<T: Send + Sync>() {}
    assert_traits::<Classifier>();
    assert_traits::<DirContext>();
    assert!(std::mem::size_of::<DirContext>() <= 32);
}

#[test]
fn scan_order_and_parallel_queries() {
    let c = linux("/home/alice");
    let parent = Path::new("/home/alice");
    let context = c.enter_dir(c.root_class(parent), parent);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let c = &c;
            let context = &context;
            scope.spawn(move || {
                let path = Path::new("/home/alice/.config");
                let class = c.dir_class(context, OsStr::new(".config"), path);
                assert_eq!(class.0, Category::Config);
                let cfg = c.enter_dir(class, path);
                let cached = c.dir_class(
                    &cfg,
                    OsStr::new("Cache"),
                    Path::new("/home/alice/.config/Cache"),
                );
                assert_eq!(cached.0, Category::Cache);
                assert_eq!(
                    c.file_class(context, OsStr::new(".bashrc")),
                    Category::Config
                );
            });
        }
    });
}

#[test]
fn all_static_texts_have_english() {
    for specs in [
        rules::LINUX_DIRS,
        rules::LINUX_FILES,
        rules::LINUX_HOME,
        rules::MAC_DIRS,
        rules::MAC_HOME,
        rules::WIN_DIRS,
        rules::WIN_FILES,
        rules::WIN_HOME,
        rules::COMMON_HOME,
    ] {
        for (_, _, text) in specs {
            assert!(!text.en.is_empty());
            assert!(!text.en.chars().any(|c| ('一'..='鿿').contains(&c)));
        }
    }
    for class in CLASSES {
        assert!(!class.label.en.is_empty());
        assert!(!class.desc.en.chars().any(|c| ('一'..='鿿').contains(&c)));
    }
}

#[test]
fn backup_beats_core_and_unowned_backup_has_no_effect() {
    let mut db = PkgDb::new(Os::Linux);
    db.insert_file(Path::new("/boot/settings"), "bootloader");
    db.insert_backup(Path::new("/boot/settings"));
    db.insert_backup(Path::new("/data/unowned"));
    let c = Classifier::with_options(
        Some(Arc::new(db)),
        &[],
        ClassifierOptions::for_os(Os::Linux),
    );
    assert_eq!(
        c.explain(Path::new("/boot/settings"), false).0,
        Category::Config
    );
    assert_eq!(
        c.explain(Path::new("/data/unowned"), false).0,
        Category::Other
    );
}

#[test]
fn app_rules_do_not_replace_fixed_rules() {
    let mut db = PkgDb::new(Os::Linux);
    db.insert_app_dir(Path::new("/usr"), "不要覆盖");
    db.insert_app_dir(Path::new("/custom/app"), "Demo");
    let c = Classifier::with_options(
        Some(Arc::new(db)),
        &[],
        ClassifierOptions::for_os(Os::Linux),
    );
    assert_eq!(
        c.explain(Path::new("/usr"), true).1.get(Lang::En),
        "System programs /usr"
    );
    let (_, id) = c.root_class(Path::new("/custom/app/bin"));
    assert_eq!(c.reason(id).get(Lang::En), "Installed program: Demo");
}

#[cfg(unix)]
#[test]
fn non_utf8_home_file_package_and_swap_paths_are_lossless() {
    use std::os::unix::ffi::OsStrExt;
    let home = Path::new(OsStr::from_bytes(b"/home/\xffalice"));
    let file = Path::new(OsStr::from_bytes(b"/home/\xffalice/\xfepackage"));
    let swap = PathBuf::from(OsStr::from_bytes(b"/data/\xffswap"));
    let mut db = PkgDb::new(Os::Linux);
    db.insert_file(file, "demo");
    let mut options = ClassifierOptions::for_os(Os::Linux);
    options.homes = Some(vec![home.to_path_buf()]);
    let c = Classifier::with_options(Some(Arc::new(db)), std::slice::from_ref(&swap), options);
    let ctx = c.enter_dir(c.root_class(home), home);
    assert_eq!(
        c.file_class(&ctx, OsStr::from_bytes(b"\xfepackage")),
        Category::System
    );
    assert_eq!(
        c.file_class(&ctx, OsStr::from_bytes(b"\xfe.part")),
        Category::Cache
    );
    assert_eq!(
        c.file_class(&ctx, OsStr::from_bytes(b".\xfe")),
        Category::Config
    );
    let config = Path::new(OsStr::from_bytes(b"/home/\xffalice/.config"));
    assert_eq!(c.root_class(config).0, Category::Config);
    assert_eq!(
        c.explain(file, false).1.get(Lang::En),
        "Installed by package demo"
    );
    let parent = Path::new("/data");
    assert_eq!(
        c.file_class(
            &c.enter_dir(c.root_class(parent), parent),
            OsStr::from_bytes(b"\xffswap")
        ),
        Category::Core
    );
    assert_eq!(c.explain(&swap, false).0, Category::Core);
}

#[test]
fn direct_windows_calls_normalize_separators_and_unicode() {
    let options = ClassifierOptions::for_os(Os::Windows);
    let c = Classifier::with_options(None, &[], options);
    let root = c.enter_dir(c.root_class(Path::new("C:/")), Path::new("C:/"));
    assert_eq!(
        c.dir_class(&root, OsStr::new("WINDOWS"), Path::new("c:/WINDOWS"))
            .0,
        Category::System
    );
    let data = Path::new("C:/ProgramData/App");
    let ctx = c.enter_dir(c.root_class(data), data);
    let folder = |name: &str| c.dir_class(&ctx, OsStr::new(name), &data.join(name)).0;
    // 与旧版 lower() 有意不同：Kelvin 符号不转 K，长 s 和无点 i 则映射到 S / I。
    assert_eq!(folder("VkCache"), Category::Cache);
    assert_eq!(folder("V\u{212a}Cache"), Category::Other);
    assert_eq!(folder("CacheſTorage"), Category::Cache);
    assert_eq!(folder("DerıvedData"), Category::Cache);
    assert_eq!(
        c.file_class(&ctx, OsStr::new("download.LoG")),
        Category::Cache
    );
}

#[test]
fn registry_prefix_uses_the_same_windows_name_equivalence() {
    let mut options = ClassifierOptions::for_os(Os::Windows);
    options.homes = Some(vec![PathBuf::from("C:/Users/Alice")]);
    let c = Classifier::with_options(None, &[], options);
    let home = Path::new("c:/users/ALICE");
    let ctx = c.enter_dir(c.root_class(home), home);
    for name in ["NTUSER.DAT", "NTUſER.DaT"] {
        assert_eq!(c.file_class(&ctx, OsStr::new(name)), Category::Config);
        assert_eq!(
            c.explain(Path::new(&format!("C:/Users/Alice/{name}")), false)
                .0,
            Category::Config
        );
    }
    assert_eq!(c.file_class(&ctx, OsStr::new("NTUSERDAT")), Category::User);
}

#[test]
fn injected_unicode_drive_uses_character_boundaries() {
    let mut options = ClassifierOptions::for_os(Os::Windows);
    options.env.insert("SystemDrive".into(), "Å:".into());
    let c = Classifier::with_options(None, &[], options);
    assert_eq!(c.root_class(Path::new("Å:/Windows")).0, Category::System);
    assert_eq!(
        c.explain(Path::new("Å:/pagefile.sys"), false).0,
        Category::Core
    );
    assert_eq!(drive_end(Os::Windows, "Å:relative".as_bytes()), 3);
}

/// 2.1 的名字规则。每条是路径、是否目录、类别和说明里应有的文字；`explain` 与扫描走同一套规则。
fn check(os: Os, home: &str, cases: &[(&str, bool, Category, &str)]) {
    let mut options = ClassifierOptions::for_os(os);
    options.homes = Some(vec![home.into()]);
    let c = Classifier::with_options(None, &[], options);
    for (path, is_dir, category, reason) in cases {
        let path = path.replace('~', home);
        let (actual, text) = c.explain(Path::new(&path), *is_dir);
        assert!(
            actual == *category && text.zh.contains(reason),
            "{path}: {actual:?} {}",
            text.zh
        );
    }
}

#[test]
fn agent_files_are_recognised_on_windows() {
    use Category::{Agent, Cache, Config, System, User};
    check(
        Os::Windows,
        "C:\\Users\\Bob",
        &[
            ("~\\.claude", true, Agent, "Claude Code 的数据"),
            (
                "~\\.claude\\projects\\D--x\\a.jsonl",
                false,
                Agent,
                "会话记录",
            ),
            (
                "~\\.claude\\projects\\D--x\\memory\\MEMORY.md",
                false,
                Agent,
                "记忆",
            ),
            (
                "~\\.claude\\settings.json",
                false,
                Config,
                "Claude Code 的设置",
            ),
            ("~\\.claude\\.credentials.json", false, Config, "登录凭据"),
            (
                "~\\.claude\\shell-snapshots\\x.sh",
                false,
                Cache,
                "Claude Code 的缓存",
            ),
            ("~\\.claude.json", false, Config, "Claude Code 的设置"),
            (
                "~\\AppData\\Local\\Temp\\claude\\s\\1\\out.bin",
                false,
                Cache,
                "Claude Code 的临时工作区",
            ),
            (
                "~\\AppData\\Local\\Temp\\codex-artifact-session-x",
                true,
                Cache,
                "Codex 的临时工作区",
            ),
            ("~\\AppData\\Local\\Temp\\other", true, Cache, "临时文件"),
            (
                "~\\.codex\\sessions\\2026\\r.jsonl",
                false,
                Agent,
                "Codex 的会话记录",
            ),
            (
                "~\\.codex\\thread_history_1.sqlite",
                false,
                Agent,
                "Codex 的会话记录",
            ),
            ("~\\.codex\\logs_2.sqlite-wal", false, Cache, "Codex 的缓存"),
            (
                "~\\.codex\\packages\\daemon\\releases",
                true,
                Agent,
                "程序组件",
            ),
            (
                "~\\.gemini\\antigravity-cli\\brain",
                true,
                Agent,
                "Antigravity 的会话记录",
            ),
            (
                "~\\.gemini\\tmp\\x\\chats",
                true,
                Agent,
                "Gemini CLI 的会话记录",
            ),
            (
                "~\\AppData\\Local\\Packages\\OpenAI.Codex_2p2nqsd0c76g0\\LocalCache",
                true,
                Agent,
                "Codex 的数据",
            ),
            (
                "~\\AppData\\Local\\Packages\\Microsoft.Photos_x",
                true,
                Category::Other,
                "应用商店",
            ),
            (
                "~\\AppData\\Local\\Claude-Data\\x\\Cache\\f",
                false,
                Cache,
                "Claude 桌面版 的缓存",
            ),
            (
                "~\\AppData\\Local\\Claude-Data\\x\\run.log",
                false,
                Cache,
                "Claude 桌面版 的缓存",
            ),
            // Cursor 的聊天记录在看起来像设置数据库的文件里
            (
                "~\\AppData\\Roaming\\Cursor\\User\\globalStorage\\state.vscdb",
                false,
                Agent,
                "Cursor 的会话记录",
            ),
            (
                "~\\AppData\\Local\\ms-playwright-mcp\\mcp-chrome",
                true,
                Config,
                "登录凭据",
            ),
            // 项目里的文件，盘符和位置都不限
            ("D:\\work\\app\\AGENTS.md", false, Agent, "多个 AI 助手共用"),
            ("D:\\work\\app\\claude.md", false, Agent, "Claude Code"),
            ("D:\\work\\app\\.cursorrules", false, Agent, "Cursor"),
            (
                "D:\\work\\app\\.claude\\worktrees\\x\\main.rs",
                false,
                Agent,
                "可能有未提交的改动",
            ),
            ("D:\\work\\app\\README.md", false, User, "其他磁盘上的文件"),
            // 已安装程序自带的同名文件不算
            (
                "C:\\Program Files\\Tool\\AGENTS.md",
                false,
                System,
                "Program Files",
            ),
            // 已经在回收站和临时目录里的，不再单独标出来
            ("D:\\$RECYCLE.BIN\\S-1\\.claude", true, Cache, "回收站"),
        ],
    );
}

#[test]
fn agent_files_are_recognised_on_unix() {
    use Category::{Agent, Cache, Config, User};
    check(
        Os::Linux,
        "/home/alice",
        &[
            (
                "/tmp/claude-1000/x",
                true,
                Cache,
                "Claude Code 的临时工作区",
            ),
            (
                "~/.local/share/opencode/opencode.db-wal",
                false,
                Agent,
                "OpenCode 的会话记录",
            ),
            ("~/.local/share/opencode/snapshot/a", false, Agent, "检查点"),
            (
                "~/.cache/huggingface/hub/models--x",
                true,
                Agent,
                "Hugging Face 下载的模型",
            ),
            ("~/.cache/huggingface/token", false, Config, "登录凭据"),
            (
                "~/.cache/huggingface/xet",
                true,
                Cache,
                "Hugging Face 的缓存",
            ),
            ("~/.cache/other", true, Cache, "用户缓存"),
            (
                "~/.ollama/models/blobs/sha256-1",
                false,
                Agent,
                "Ollama 下载的模型",
            ),
            (
                "~/code/app/.aider.chat.history.md",
                false,
                Agent,
                "Aider 的会话记录",
            ),
            (
                "~/code/app/.aider.tags.cache.v4",
                true,
                Cache,
                "Aider 的缓存",
            ),
            ("~/code/app/notes.md", false, User, "个人文件"),
        ],
    );
    check(
        Os::Macos,
        "/Users/carol",
        &[
            (
                "~/Library/Application Support/Claude/logs",
                true,
                Cache,
                "Claude 桌面版 的缓存",
            ),
            (
                "~/Library/Application Support/Claude/vm_bundles",
                true,
                Agent,
                "程序组件",
            ),
            (
                "/private/tmp/claude-501",
                true,
                Cache,
                "Claude Code 的临时工作区",
            ),
            (
                "~/Library/Caches/llama.cpp/m.gguf",
                false,
                Agent,
                "llama.cpp 下载的模型",
            ),
        ],
    );
}

#[test]
fn other_drives_and_app_data_are_no_longer_a_grey_area() {
    use Category::{Cache, Config, Core, Other, System, User};
    check(
        Os::Windows,
        "C:\\Users\\Bob",
        &[
            ("D:\\", true, User, "其他磁盘上的文件"),
            ("D:\\Movies\\a.mkv", false, User, "其他磁盘上的文件"),
            ("C:\\SomeVendor", true, Other, "磁盘根目录"),
            ("D:\\$RECYCLE.BIN", true, Cache, "回收站"),
            ("E:\\System Volume Information", true, Core, "系统还原点"),
            ("D:\\pagefile.sys", false, Core, "页面文件"),
            ("C:\\AMD", true, Cache, "安装包解压"),
            // 自己收集的驱动不能当成安装残留
            ("D:\\AMD", true, User, "其他磁盘上的文件"),
            ("D:\\big.iso.downloading", false, Cache, "没有下载完"),
            // Steam 库在哪个盘、是不是在 Program Files 里都认得
            (
                "D:\\Steam\\steamapps\\common\\Game",
                true,
                System,
                "在 Steam 里卸载",
            ),
            (
                "D:\\Steam\\steamapps\\shadercache\\1",
                true,
                Cache,
                "着色器缓存",
            ),
            (
                "C:\\Program Files (x86)\\Steam\\steamapps\\downloading",
                true,
                Cache,
                "没有下完",
            ),
            // 游戏自己的 temp 目录不是 Steam 的临时文件
            (
                "D:\\Steam\\steamapps\\common\\Game\\temp",
                true,
                System,
                "在 Steam 里卸载",
            ),
            // 应用数据里的零碎文件
            (
                "~\\AppData\\Roaming\\Zotero\\logs",
                true,
                Cache,
                "应用的缓存",
            ),
            (
                "~\\AppData\\Roaming\\Zotero\\prefs.ini",
                false,
                Config,
                "应用的设置文件",
            ),
            (
                "~\\AppData\\Roaming\\Zotero\\Local State",
                false,
                Config,
                "应用的设置文件",
            ),
            (
                "~\\AppData\\Local\\foo-updater\\pending",
                true,
                Cache,
                "自动更新",
            ),
            ("~\\AppData\\Local\\x\\foo-updater", true, Other, "AppData"),
            (
                "~\\AppData\\Local\\Programs\\Editor",
                true,
                System,
                "当前用户",
            ),
            // 名字里有 Cache，卸载和修复程序时却要用
            (
                "~\\AppData\\Local\\Package Cache\\x",
                true,
                Other,
                "卸载或修复",
            ),
            (
                "~\\AppData\\Local\\Microsoft\\Windows\\Fonts\\a.ttf",
                false,
                System,
                "字体",
            ),
            ("C:\\texlive\\2026\\bin", true, System, "磁盘根目录的软件"),
            ("~\\AppData\\Roaming\\.minecraft\\saves", true, User, "存档"),
            // 个人项目里的 logs 可能是实验记录
            ("D:\\train\\logs", true, User, "其他磁盘上的文件"),
            ("D:\\photos\\Thumbs.db", false, Cache, "缩略图"),
            ("D:\\photos\\desktop.ini", false, Config, "显示设置"),
        ],
    );
}

#[test]
fn rebuildable_folders_are_named_but_not_called_cache() {
    use Category::{Cache, Other, System, User};
    check(
        Os::Windows,
        "C:\\Users\\Bob",
        &[
            ("D:\\app\\node_modules\\left-pad", true, User, "npm install"),
            ("D:\\app\\.venv\\Lib", true, User, "虚拟环境"),
            ("D:\\app\\__pycache__", true, Cache, "缓存文件夹"),
            ("D:\\game\\.godot\\imported", true, Cache, "Godot"),
            // 版本库内部的同名目录是历史，不是日志或缓存
            ("D:\\app\\.git\\logs\\HEAD", false, User, "版本历史"),
            ("D:\\app\\.git\\cache", true, User, "版本历史"),
            ("C:\\vendor\\.git\\x.log", false, Other, "版本历史"),
            (
                "~\\AppData\\Local\\Docker\\wsl\\logs",
                true,
                Other,
                "容器镜像",
            ),
            (
                "C:\\Program Files\\nodejs\\node_modules",
                true,
                System,
                "Program Files",
            ),
        ],
    );
    check(
        Os::Linux,
        "/home/alice",
        &[(
            "/var/lib/docker/overlay2/x/diff/var/cache",
            true,
            Other,
            "容器镜像",
        )],
    );
}

/// 标成缓存就是告诉用户可以清理，所以删掉以后可能得不回来的内容都不能算。
#[test]
fn possibly_unique_content_is_never_called_cache() {
    use Category::{Agent, Cache, Config, Other, System, User};
    check(
        Os::Windows,
        "C:\\Users\\Bob",
        &[
            // 日志、备份类后缀只在应用数据里算缓存，备份在哪里都不算
            ("D:\\experiment\\run.log", false, User, "其他磁盘上的文件"),
            ("~\\Documents\\thesis.bak", false, User, "个人文件"),
            ("~\\Desktop\\export.dmp", false, User, "个人文件"),
            ("~\\Downloads\\disk.iso.part", false, Cache, "没有下载完"),
            ("C:\\work\\result.log", false, Other, "磁盘根目录"),
            ("~\\AppData\\Roaming\\App\\app.log", false, Cache, "日志"),
            (
                "~\\AppData\\Roaming\\App\\app.log.old",
                false,
                Cache,
                "日志",
            ),
            (
                "~\\AppData\\Roaming\\App\\data.bak",
                false,
                Other,
                "应用数据",
            ),
            (
                "~\\AppData\\Roaming\\App\\data.old",
                false,
                Other,
                "应用数据",
            ),
            ("~\\.codex\\state.json.bak", false, Agent, "Codex"),
            // 盘根目录的临时文件夹常被当成工作目录
            ("C:\\temp\\Job-1.inp", false, User, "工作目录"),
            ("D:\\tmp\\model.odb", false, User, "工作目录"),
            // 旧系统可以清理，里面的个人文件要先确认
            (
                "C:\\Windows.old\\Windows\\x.dll",
                false,
                Cache,
                "旧版 Windows",
            ),
            (
                "C:\\Windows.old\\Users\\Bob\\a.docx",
                false,
                User,
                "旧版 Windows",
            ),
            ("D:\\Config.Msi", true, System, "回滚"),
            ("D:\\found.000", true, Other, "磁盘检查"),
            ("D:\\lab\\.ipynb_checkpoints", true, User, "Jupyter"),
            ("D:\\web\\.playwright-mcp", true, Agent, "Playwright"),
            ("~\\AppData\\Local\\DiskMap\\saved", true, Other, "DiskMap"),
            (
                "~\\AppData\\Local\\Microsoft\\OneDrive\\settings\\Personal",
                true,
                Config,
                "OneDrive",
            ),
            (
                "~\\AppData\\Local\\App\\Service Worker\\Database",
                true,
                Other,
                "离线数据",
            ),
            (
                "~\\AppData\\Local\\App\\Service Worker\\CacheStorage",
                true,
                Cache,
                "离线缓存",
            ),
            // AI 工具目录里的版本库也不按名字判断
            ("~\\.claude\\logs", true, Cache, "缓存或日志"),
            ("~\\.claude\\.git\\logs", true, Agent, "Claude Code"),
            (
                "~\\.codex\\memories\\.git\\logs\\refs\\fix.log",
                false,
                Agent,
                "Codex",
            ),
        ],
    );
    check(
        Os::Linux,
        "/home/alice",
        &[
            (
                "/var/lib/kafka/t-0/00000000000000000000.log",
                false,
                Other,
                "/var",
            ),
            ("~/.local/share/app/app.log", false, Cache, "日志"),
            ("~/notes.txt~", false, User, "个人文件"),
        ],
    );
}

#[test]
fn leveldb_write_ahead_logs_are_data() {
    let mut options = ClassifierOptions::for_os(Os::Windows);
    options.homes = Some(vec!["C:\\Users\\Bob".into()]);
    let c = Classifier::with_options(None, &[], options);
    let folder = "C:\\Users\\Bob\\AppData\\Roaming\\App\\Local Storage\\leveldb";
    let category = |name: &str| c.explain(Path::new(&format!("{folder}\\{name}")), false).0;
    assert_eq!(category("000003.log"), Category::Other);
    for name in ["app.log", "20261226.log", "1.log", "LOG.old"] {
        assert_eq!(category(name), Category::Cache, "{name}");
    }
}

#[test]
fn origins_follow_folders_and_file_names() {
    let mut options = ClassifierOptions::for_os(Os::Windows);
    options.homes = Some(vec!["C:\\Users\\Bob".into()]);
    let c = Classifier::with_options(None, &[], options);
    let of_dir = |path: &str| {
        let origin = c.dir_origin(c.root_class(Path::new(path)))?;
        Some((tool(origin.tool)?.key, origin.part))
    };
    let of_file = |dir: &str, name: &str| {
        let origin = c.file_origin(c.root_class(Path::new(dir)), OsStr::new(name))?;
        Some((tool(origin.tool)?.key, origin.part))
    };
    assert_eq!(
        of_dir("C:\\Users\\Bob\\.claude\\projects\\x"),
        Some(("claude-code", Part::Sessions))
    );
    assert_eq!(
        of_dir("C:\\Users\\Bob\\AppData\\Local\\Temp\\claude\\s"),
        Some(("claude-code", Part::Temp))
    );
    assert_eq!(of_dir("C:\\Users\\Bob\\AppData\\Local\\Temp"), None);
    assert_eq!(
        of_file("D:\\work", "AGENTS.md"),
        Some(("shared", Part::Memory))
    );
    assert_eq!(
        of_file("C:\\Users\\Bob\\.codex", "auth.json"),
        Some(("codex", Part::Secret))
    );
    // 工具目录里认不出用途的文件，仍然知道是谁的
    assert_eq!(
        of_file("C:\\Users\\Bob\\.codex", "whatever.bin"),
        Some(("codex", Part::Data))
    );
    assert_eq!(of_file("D:\\work", "notes.txt"), None);
}

#[test]
fn app_names_come_from_the_folder() {
    let mut options = ClassifierOptions::for_os(Os::Windows);
    options.homes = Some(vec!["C:\\Users\\Bob".into()]);
    let c = Classifier::with_options(None, &[], options);
    let home = "C:\\Users\\Bob";
    for (path, is_dir, expected) in [
        ("AppData\\Roaming\\Zotero\\x\\y.db", false, Some("Zotero")),
        (
            "AppData\\Local\\Google\\Chrome\\User Data",
            true,
            Some("Google Chrome"),
        ),
        ("AppData\\Local\\Google", true, Some("Google")),
        (
            "AppData\\Local\\Packages\\Microsoft.WindowsTerminal_8wekyb3d8bbwe\\x",
            true,
            Some("Microsoft.WindowsTerminal"),
        ),
        ("AppData\\Local\\Packages", true, None),
        (
            "AppData\\Local\\Programs\\Editor\\e.exe",
            false,
            Some("Editor"),
        ),
        ("AppData\\Local\\Temp\\x", true, None),
        ("AppData\\Local\\loose.db", false, None),
        ("AppData\\Local", true, None),
        (".comsol\\v64\\a", false, Some("comsol")),
        (".gitconfig", false, None),
        ("Documents\\a.txt", false, None),
    ] {
        let path = format!("{home}\\{path}");
        assert_eq!(
            c.app_name(Path::new(&path), is_dir).as_deref(),
            expected,
            "{path}"
        );
    }
    assert_eq!(
        c.app_name(Path::new("c:/programdata/NVIDIA/x"), true),
        Some("NVIDIA x".into())
    );
}
