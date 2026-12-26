//! 虚构的 Windows 系统盘。目录和大小都是编的，分类、统计和界面走真实代码，
//! 供截图和调试界面使用，不会读到本机的任何文件。
//!
//! ```text
//! cargo run --release -p diskmap-core --features server --example demo -- [端口] [令牌]
//! ```

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use diskmap_core::app::App;
use diskmap_core::classify::{Classifier, ClassifierOptions, DirClass};
use diskmap_core::index::{DirId, Index, NewDir, NewFile};
use diskmap_core::pkgdb::PkgDb;
use diskmap_core::platform::Os;
use diskmap_core::procinfo::{Kind, ProcInfo, ProcessMap, Usage};
use diskmap_core::saved::Store;
use diskmap_core::scan::{Progress, Scan, ScanMethod, ScanState};
use diskmap_core::server::{ServeOptions, serve_with_app};

const GB: f64 = 1_073_741_824.0;
const HOME: &str = r"Users\alex";

/// 单个大文件：路径（`~` 是主目录）、大小（GB）。
const FILES: &[(&str, f64)] = &[
    (r"hiberfil.sys", 12.7),
    (r"pagefile.sys", 9.5),
    (r"swapfile.sys", 0.25),
    // 视频、照片、下载
    (r"~\Videos\Fieldwork\HarborCam.mxf", 14.6),
    (r"~\Videos\Fieldwork\Dawn-Ferry.mxf", 9.46),
    (r"~\Videos\Fieldwork\Pier.mxf", 6.76),
    (r"~\Videos\Fieldwork\Reef.mxf", 4.04),
    (r"~\Videos\Edits\Cut-04.mkv", 8.28),
    (r"~\Videos\Edits\Low-Tide.mkv", 5.2),
    (r"~\Videos\Edits\Boathouse.mp4", 2.91),
    (r"~\Documents\VirtualLab\Breakwater.vhdx", 7.1),
    (r"~\Documents\VirtualLab\Inlet.vhdx", 2.3),
    (r"~\Downloads\Larkspur.iso", 5.75),
    (r"~\Downloads\Field.zip", 3.12),
    (r"~\Downloads\River-Setup.exe", 1.57),
    // AI 工具
    (
        r"~\AppData\Roaming\Cursor\User\globalStorage\state.vscdb",
        11.8,
    ),
    (
        r"~\AppData\Roaming\Cursor\User\globalStorage\state.vscdb.backup",
        4.6,
    ),
    (r"~\.ollama\models\blobs\sha256-3f8c01", 13.2),
    (r"~\.ollama\models\blobs\sha256-a91e47", 5.9),
    (r"~\.ollama\models\blobs\sha256-c6620d", 3.4),
    (r"~\.ollama\models\blobs\sha256-e07b5a", 1.9),
    (r"~\.codex\logs_2.sqlite", 0.92),
    (r"~\.codex\packages\codex-0.160.0\codex.exe", 0.34),
    (r"~\.codex\packages\codex-0.158.2\codex.exe", 0.33),
    (r"~\.local\bin\claude.exe", 0.24),
    (r"~\AppData\Local\Programs\cursor\Cursor.exe", 0.21),
    (r"~\AppData\Local\cursor-updater\installer.exe", 0.72),
    // cargo 的编译目录靠这两个文件认出来
    (r"~\Projects\larkvale\target\.rustc_info.json", 0.000_002),
    (r"~\Projects\larkvale\target\CACHEDIR.TAG", 0.000_001),
    // 程序和游戏
    (r"Program Files\Tideglass\Tideglass.exe", 0.18),
    (r"Program Files\Tideglass\Content\Tideglass.pak", 19.4),
    (r"Program Files\Tideglass\Content\Coast.pak", 9.6),
    (r"Program Files\Tideglass\Content\Weather.pak", 5.18),
    (r"Program Files\Tideglass\Content\Waves.pak", 3.19),
    (r"Program Files\Tideglass\Content\Textures\Dunes.pak", 3.32),
    (r"Program Files\Tideglass\Content\Textures\Surf.pak", 1.86),
    (r"Program Files\Tideglass\Content\Textures\Reeds.pak", 1.6),
    (r"Program Files\Reedhaven\Content\Reedhaven.pak", 13.0),
    (r"Program Files\Reedhaven\Content\Canopy.pak", 6.2),
    (r"Program Files\Reedhaven\Content\Mist.pak", 2.7),
    (r"Program Files\Slatefern Edit\SlatefernEdit.exe", 0.42),
    (r"Program Files\Slatefern Edit\render.dll", 0.61),
    // 应用数据
    (r"ProgramData\Quillbay Lab\Models\estuary-01.bin", 5.1),
    (r"ProgramData\Quillbay Lab\Models\estuary-02.bin", 3.0),
    (r"System Volume Information\rp-a31.dat", 2.9),
    (r"System Volume Information\rp-b57.dat", 1.7),
    (r"$Recycle.Bin\S-1-5-21-1001\$Ra4c7.mxf", 2.66),
    (r"$Recycle.Bin\S-1-5-21-1001\$Rb18d.zip", 0.94),
];

/// 成批的文件：文件夹、名字（`#` 换成序号）、子文件夹数、文件总数、总大小（GB）。
const GROUPS: &[(&str, &str, u32, u32, f64)] = &[
    (r"~\Pictures\Coast", "DSC_#.ARW", 0, 460, 11.5),
    (r"~\Pictures\Family", "IMG_#.jpg", 9, 2600, 6.4),
    (r"~\Music", "track-#.flac", 24, 310, 7.2),
    (r"~\Documents\Notes", "note-#.md", 12, 840, 0.06),
    (r"~\Documents\Papers", "paper-#.pdf", 6, 420, 1.3),
    (r"~\Downloads", "attachment-#.pdf", 0, 260, 0.9),
    // 项目
    (r"~\Projects\tidepool\src", "part-#.ts", 18, 420, 0.03),
    (
        r"~\Projects\tidepool\node_modules",
        "index-#.js",
        900,
        41_000,
        1.9,
    ),
    (
        r"~\Projects\tidepool\.git\objects",
        "pack-#",
        120,
        2_600,
        0.8,
    ),
    (r"~\Projects\larkvale\src", "mod-#.rs", 9, 160, 0.01),
    (
        r"~\Projects\larkvale\target\release\deps",
        "liblark-#.rlib",
        0,
        1_900,
        6.8,
    ),
    (
        r"~\Projects\larkvale\.claude\worktrees\fix-tides",
        "mod-#.rs",
        9,
        900,
        0.7,
    ),
    (
        r"~\Projects\quill-notebook\.venv\Lib\site-packages",
        "module-#.pyd",
        260,
        16_000,
        4.4,
    ),
    // AI 工具
    (
        r"~\.claude\projects\C--Users-alex-Projects-tidepool",
        "session-#.jsonl",
        0,
        118,
        2.7,
    ),
    (
        r"~\.claude\projects\C--Users-alex-Projects-larkvale",
        "session-#.jsonl",
        0,
        74,
        1.6,
    ),
    (
        r"~\.claude\projects\C--Users-alex-Projects-larkvale\memory",
        "note-#.md",
        0,
        14,
        0.0001,
    ),
    (r"~\.claude\file-history", "edit-#", 60, 2_400, 0.42),
    (r"~\.claude\plugins", "plugin-#.md", 12, 600, 0.11),
    (r"~\.claude\skills", "SKILL-#.md", 8, 60, 0.002),
    (r"~\.claude\shell-snapshots", "snapshot-#.sh", 0, 210, 0.05),
    (
        r"~\AppData\Local\Temp\claude\tidepool\scratchpad",
        "frame-#.png",
        14,
        3_200,
        4.3,
    ),
    (
        r"~\AppData\Local\Temp\claude\larkvale\scratchpad",
        "build-#.o",
        22,
        2_900,
        2.6,
    ),
    (r"~\.codex\sessions\2026", "rollout-#.jsonl", 12, 420, 2.2),
    (r"~\.codex\skills", "skill-#.md", 6, 40, 0.001),
    (
        r"~\AppData\Roaming\Cursor\User\workspaceStorage",
        "state-#.vscdb",
        40,
        160,
        1.7,
    ),
    (
        r"~\AppData\Roaming\Cursor\CachedData",
        "chunk-#.js",
        6,
        900,
        0.8,
    ),
    (
        r"~\AppData\Local\Programs\cursor\resources",
        "app-#.asar",
        4,
        700,
        0.6,
    ),
    (r"~\.gemini\antigravity\brain", "step-#.md", 34, 900, 1.2),
    (r"~\.gemini\tmp", "chat-#.json", 20, 160, 0.2),
    (
        r"~\.cache\huggingface\hub",
        "model-#.safetensors",
        5,
        40,
        6.3,
    ),
    // 缓存和应用数据
    (r"~\AppData\Local\Temp", "tmp-#.dat", 30, 3_400, 1.8),
    (
        r"~\AppData\Local\npm-cache\_cacache\content-v2",
        "blob-#",
        256,
        22_000,
        3.1,
    ),
    (r"~\AppData\Local\uv\cache", "wheel-#.whl", 90, 9_000, 2.6),
    (
        r"~\AppData\Local\Slatefern Edit\Cache",
        "preview-#.bin",
        12,
        2_800,
        4.4,
    ),
    (
        r"~\AppData\Local\Quillbay Lab\Workbench",
        "workspace-#.db",
        7,
        60,
        5.6,
    ),
    (
        r"~\AppData\Roaming\Cinderloom\Library",
        "sample-#.dat",
        8,
        420,
        2.4,
    ),
    (
        r"~\AppData\Roaming\Cinderloom",
        "preset-#.json",
        0,
        90,
        0.01,
    ),
    (r"~\.config\tidepool", "profile-#.toml", 3, 40, 0.02),
    (r"~\.ssh", "key-#", 0, 6, 0.00001),
    // 程序
    (
        r"Program Files\Tideglass\Content\Scripts",
        "script-#.pak",
        40,
        5_200,
        0.9,
    ),
    (
        r"Program Files\Slatefern Edit\Resources",
        "presets-#.dat",
        6,
        240,
        6.6,
    ),
    (
        r"Program Files\Quillbay Lab\Runtime",
        "quill-runtime-#.dll",
        8,
        900,
        5.4,
    ),
    (
        r"Program Files\Cinderloom\Samples",
        "loom-#.wav",
        14,
        1_900,
        4.9,
    ),
    (r"Program Files (x86)\Marlstone", "marl-#.dll", 9, 620, 1.9),
    (
        r"ProgramData\Slatefern Edit\Library",
        "palette-#.dat",
        4,
        120,
        2.6,
    ),
    (r"ProgramData\Package Cache", "bundle-#.msi", 24, 110, 1.6),
    // Windows
    (r"Windows\System32", "module-#.dll", 0, 4_300, 3.4),
    (
        r"Windows\System32\DriverStore\FileRepository",
        "driver-#.sys",
        640,
        7_800,
        5.6,
    ),
    (r"Windows\System32\drivers", "drv-#.sys", 0, 460, 0.2),
    (r"Windows\System32\config", "HIVE-#", 0, 24, 0.28),
    (r"Windows\WinSxS", "component-#.dll", 9_600, 72_000, 9.7),
    (r"Windows\Installer", "patch-#.msi", 0, 310, 4.1),
    (
        r"Windows\SoftwareDistribution\Download",
        "update-#.cab",
        18,
        900,
        4.7,
    ),
    (r"Windows\Fonts", "font-#.ttf", 0, 480, 0.8),
    (r"Windows\Logs", "log-#.etl", 9, 300, 0.5),
    (r"Windows.old\Windows", "old-#.dll", 2_400, 38_000, 9.2),
    (r"Windows.old\Program Files", "old-#.dat", 90, 4_100, 3.6),
    (r"Windows.old\Users\alex\Videos", "clip-#.mp4", 0, 24, 3.3),
];

/// 正在运行的程序和它们用着的文件。
const RUNNING: &[(&str, &str, Kind)] = &[
    (r"pagefile.sys", "System", Kind::Swap),
    (r"swapfile.sys", "System", Kind::Swap),
    (
        r"Program Files\Slatefern Edit\SlatefernEdit.exe",
        "SlatefernEdit.exe",
        Kind::Exe,
    ),
    (
        r"Program Files\Slatefern Edit\render.dll",
        "SlatefernEdit.exe",
        Kind::Lib,
    ),
    (r"~\.local\bin\claude.exe", "claude.exe", Kind::Exe),
    (
        r"~\AppData\Local\Programs\cursor\Cursor.exe",
        "Cursor.exe",
        Kind::Exe,
    ),
];

#[derive(Default)]
struct Folder {
    folders: BTreeMap<String, Folder>,
    files: BTreeMap<String, u64>,
}

impl Folder {
    fn at(&mut self, path: &str) -> &mut Folder {
        let home = path.replacen('~', HOME, 1);
        home.split('\\').fold(self, |folder, name| {
            folder.folders.entry(name.into()).or_default()
        })
    }

    fn add_file(&mut self, path: &str, gb: f64) {
        let (folder, name) = path.rsplit_once('\\').unwrap_or(("", path));
        let folder = if folder.is_empty() {
            self
        } else {
            self.at(folder)
        };
        folder.files.insert(name.into(), (gb * GB) as u64);
    }

    /// 大小按固定的伪随机长尾分布，每次生成的结果相同。
    fn add_group(&mut self, path: &str, name: &str, folders: u32, count: u32, gb: f64) {
        let mut state = path.bytes().fold(0x9e37_79b9_7f4a_7c15_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let mut random = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1_u64 << 53) as f64
        };
        let weights: Vec<f64> = (0..count).map(|_| (random() * 3.6).exp()).collect();
        let scale = gb * GB / weights.iter().sum::<f64>();
        let target = self.at(path);
        for (number, weight) in weights.into_iter().enumerate() {
            let file = name.replace('#', &format!("{:04}", number + 1));
            let folder = if folders == 0 {
                &mut *target
            } else {
                let index = (random() * f64::from(folders)) as u32 + 1;
                target.folders.entry(format!("{index:04}")).or_default()
            };
            folder.files.insert(file, (weight * scale) as u64);
        }
    }

    /// 和扫描时一样逐级分类，再写入索引。
    fn write(
        &self,
        index: &mut Index,
        classifier: &Classifier,
        id: DirId,
        class: DirClass,
        path: &Path,
    ) {
        let context = classifier.enter_dir(class, path);
        let mut folders: Vec<_> = self.folders.iter().collect();
        folders.sort_by(|a, b| index.cmp_names(a.0.as_ref(), b.0.as_ref()));
        let mut files: Vec<_> = self.files.iter().collect();
        files.sort_by(|a, b| index.cmp_names(a.0.as_ref(), b.0.as_ref()));
        let folders: Vec<_> = folders
            .into_iter()
            .map(|(name, folder)| {
                let path = path.join(name);
                (
                    name,
                    folder,
                    classifier.dir_class(&context, name.as_ref(), &path),
                    path,
                )
            })
            .collect();
        let new_folders: Vec<_> = folders
            .iter()
            .map(|(name, _, class, _)| NewDir {
                name: name.as_ref(),
                class: *class,
                flags: 0,
            })
            .collect();
        let new_files: Vec<_> = files
            .into_iter()
            .map(|(name, &size)| NewFile {
                name: OsStr::new(name),
                size,
                category: classifier.file_class(&context, name.as_ref()),
                linked: false,
            })
            .collect();
        let filled = index.fill_dir(id, &new_folders, &new_files).unwrap();
        for ((_, folder, class, path), id) in folders.iter().zip(filled.dirs) {
            folder.write(index, classifier, DirId(id), *class, path);
        }
    }
}

fn full_path(path: &str) -> PathBuf {
    Path::new(r"C:\").join(path.replacen('~', HOME, 1))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let port = args
        .next()
        .map_or(0, |port| port.parse().expect("端口应为数字"));
    let token = args.next();

    let mut disk = Folder::default();
    for &(path, gb) in FILES {
        disk.add_file(path, gb);
    }
    for &(path, name, folders, count, gb) in GROUPS {
        disk.add_group(path, name, folders, count, gb);
    }

    let mut pkgdb = PkgDb::new(Os::Windows);
    for name in [
        "Tideglass",
        "Reedhaven",
        "Slatefern Edit",
        "Quillbay Lab",
        "Cinderloom",
    ] {
        pkgdb.insert_app_dir(&full_path(&format!(r"Program Files\{name}")), name);
    }
    let pkgdb = Arc::new(pkgdb);
    let classifier = Arc::new(Classifier::with_options(
        Some(pkgdb.clone()),
        &[],
        ClassifierOptions {
            os: Os::Windows,
            env: HashMap::from([("SystemDrive".into(), "C:".into())]),
            homes: Some(vec![full_path("~")]),
        },
    ));

    let root = Path::new(r"C:\");
    let class = classifier.root_class(root);
    let mut index = Index::new(Os::Windows, root, class);
    disk.write(&mut index, &classifier, DirId::ROOT, class, root);
    index.classify_marked(&classifier);
    let progress = Progress {
        state: ScanState::Done,
        error: None,
        root: root.into(),
        files: index.root().nfiles(),
        dirs: index.root().ndirs(),
        bytes: index.root().size(),
        denied: 0,
        denied_samples: Vec::new(),
        current: None,
        elapsed: Duration::from_millis(3_400),
        finished_at: Some(SystemTime::now()),
        apparent: false,
        cross_fs: true,
        fs_used: index.root().size() + (3.0 * GB) as u64,
        mounts: Vec::new(),
        skipped: Vec::new(),
        threads: 8,
        method: ScanMethod::Mft,
        fallback_reason: None,
        records: index.root().nfiles() + index.root().ndirs(),
        anomalies: 0,
    };
    let scan = Scan::from_saved(index, progress, classifier.clone()).unwrap();

    let procs = ProcInfo::with_os(Os::Windows);
    procs.install(
        RUNNING
            .iter()
            .zip(1000..)
            .map(|(&(path, name, kind), pid)| {
                let mut usage = ProcessMap::default();
                usage.insert(pid, Usage::new(name, kind));
                (full_path(path), usage)
            }),
    );

    // 设置和存盘都放在临时目录，退出时删除。
    let work = std::env::temp_dir().join(format!("diskmap-demo-{}", std::process::id()));
    let store = Store::with_cache_dir(&work);
    store.save(&scan).unwrap();
    drop(scan);
    let app = Arc::new(App::with_components(pkgdb, classifier, procs).with_saved_store(store));
    let id = app.saved_scans().unwrap()[0].id.clone();
    app.open_saved_scan(&id).unwrap();
    let mut server = serve_with_app(
        ServeOptions {
            port,
            token,
            settings_path: Some(work.join("settings.json")),
            register_instance: false,
            ..ServeOptions::default()
        },
        app,
    )
    .unwrap();
    println!("{}", server.url);

    let (stop, stopped) = mpsc::channel();
    ctrlc::set_handler(move || {
        let _ = stop.send(());
    })
    .unwrap();
    let _ = stopped.recv();
    server.shutdown();
    let _ = std::fs::remove_dir_all(&work);
}
