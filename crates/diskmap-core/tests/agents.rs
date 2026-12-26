//! AI 工具占用汇总：用真实的临时目录扫描，核对各层看到的数字一致。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use diskmap_core::analysis::{self, Snapshot, Source};
use diskmap_core::classify::{Classifier, ClassifierOptions, tools};
use diskmap_core::i18n::{self, Lang};
use diskmap_core::pkgdb::PkgDb;
use diskmap_core::platform::Os;
use diskmap_core::procinfo::ProcInfo;
use diskmap_core::scan::{Scan, ScanOptions, ScanState};
use diskmap_core::view::{ViewCache, info};
use serde_json::{Value, json};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "diskmap-agents-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        // macOS 的临时目录经过符号链接，扫描起点用真实路径。
        Self(if cfg!(windows) {
            path
        } else {
            path.canonicalize().unwrap()
        })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const FILES: &[(&str, usize)] = &[
    (".claude/projects/app/one.jsonl", 5000),
    (".claude/projects/app/memory/MEMORY.md", 300),
    (".claude/shell-snapshots/a.sh", 700),
    (".claude/settings.json", 110),
    (".claude/unknown.bin", 90),
    (".codex/sessions/2026/r.jsonl", 2000),
    (".codex/logs_2.sqlite", 8000),
    ("work/app/AGENTS.md", 50),
    ("work/app/.cursorrules", 40),
    ("work/app/main.rs", 100_000),
    ("work/app/.claude/worktrees/w/main.rs", 600),
    ("work/app/.claude.json", 70),
    // 会话目录里的日志是缓存，不算会话
    (".claude/projects/app/run.log", 40),
    // cargo 的编译目录，名字可以不叫 target；工作副本里的归那个工具
    ("work/rust/Cargo.toml", 20),
    ("work/rust/out/.rustc_info.json", 30),
    ("work/rust/out/CACHEDIR.TAG", 40),
    ("work/rust/out/debug/app.o", 7000),
    ("work/app/.claude/worktrees/w/target/.rustc_info.json", 10),
    ("work/app/.claude/worktrees/w/target/CACHEDIR.TAG", 10),
    ("work/app/.claude/worktrees/w/target/debug/w.o", 900),
    // 同名但没有标志文件，或者就是项目本身，都不算
    ("work/plain/target/result.csv", 60),
    ("work/inplace/Cargo.toml", 5),
    ("work/inplace/.rustc_info.json", 5),
    ("work/inplace/CACHEDIR.TAG", 5),
    ("work/inplace/src/main.rs", 50),
    (".cache/huggingface/hub/model.safetensors", 3000),
    (".cache/pip/wheel.whl", 500),
];

struct Fixture {
    temp: TempDir,
    scan: Scan,
    procs: ProcInfo,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new();
        for (name, size) in FILES {
            let path = name
                .split('/')
                .fold(temp.0.clone(), |path, part| path.join(part));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vec![b'x'; *size]).unwrap();
        }
        let os = Os::current();
        let mut options = ClassifierOptions::for_os(os);
        options.homes = Some(vec![temp.0.clone()]);
        let classifier = Arc::new(Classifier::with_options(None, &[], options));
        let mut options = ScanOptions::new(&temp.0);
        options.apparent = true;
        let scan = Scan::start(options, classifier);
        assert_eq!(scan.wait(), ScanState::Done);
        Self {
            temp,
            scan,
            procs: ProcInfo::with_os(os),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.temp.0.clone(), |path, part| path.join(part))
    }
}

impl Source for Fixture {
    fn snapshot(&self) -> Snapshot {
        let mut snapshot =
            Snapshot::new(self.procs.snapshot(), Arc::new(PkgDb::new(Os::current())));
        snapshot.scan = Some(self.scan.clone().into());
        snapshot
    }
    fn request_show(&self, _path: &Path, _note: &str, _now: f64) {}
}

/// 工具 → 用途 → (字节, 文件数)。
fn table(report: &Value) -> HashMap<(String, String), (u64, u64)> {
    let mut out = HashMap::new();
    for tool in report["tools"].as_array().unwrap() {
        for part in tool["parts"].as_array().unwrap() {
            out.insert(
                (
                    tool["agent"].as_str().unwrap().to_owned(),
                    part["part"].as_str().unwrap().to_owned(),
                ),
                (
                    part["bytes"].as_u64().unwrap(),
                    part["files"].as_u64().unwrap(),
                ),
            );
        }
    }
    out
}

#[test]
fn usage_is_split_by_tool_and_purpose() {
    let _lang = i18n::scope(Lang::En);
    let fixture = Fixture::new();
    let report = analysis::agents(&fixture, None).unwrap();
    let key = |tool: &str, part: &str| (tool.to_owned(), part.to_owned());
    assert_eq!(
        table(&report),
        HashMap::from([
            (key("claude-code", "sessions"), (5000, 1)),
            (key("claude-code", "memory"), (300, 1)),
            // 快照、会话目录里的日志、工作副本里编译出来的 3 个文件
            (key("claude-code", "cache"), (700 + 40 + 920, 5)),
            // 放在普通文件夹里的 .claude.json 也算
            (key("claude-code", "config"), (180, 2)),
            (key("claude-code", "data"), (90, 1)),
            (key("claude-code", "workspace"), (600, 1)),
            (key("codex", "sessions"), (2000, 1)),
            (key("codex", "cache"), (8000, 1)),
            (key("shared", "memory"), (50, 1)),
            (key("cursor", "memory"), (40, 1)),
            (key("huggingface", "models"), (3000, 1)),
        ])
    );
    // 除了用户自己的项目和 pip 的缓存，全部有归属，没有重复计算
    let own = |path: &str| {
        path.starts_with(".cache/pip")
            || path == "work/app/main.rs"
            || ["work/rust", "work/plain", "work/inplace"]
                .iter()
                .any(|project| path.starts_with(project))
    };
    let expected: usize = FILES
        .iter()
        .filter(|(path, _)| !own(path))
        .map(|(_, size)| size)
        .sum();
    assert_eq!(report["bytes"], expected);
    let order: Vec<_> = report["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| (tool["agent"].as_str().unwrap(), &tool["cleanable_bytes"]))
        .collect();
    assert_eq!(
        order,
        [
            ("codex", &json!(8000)),
            ("claude-code", &json!(1660)),
            ("huggingface", &json!(0)),
            ("shared", &json!(0)),
            ("cursor", &json!(0)),
        ]
    );
    let claude = &report["tools"][1];
    assert_eq!(claude["name"], "Claude Code");
    assert_eq!(claude["retired"], false);
    let sessions = &claude["parts"][0];
    assert_eq!(
        sessions["path"],
        fixture.path(".claude/projects").to_str().unwrap()
    );
    assert_eq!(sessions["safety"], "caution");
    // 会话目录的大小含其中的记忆，这一项自己的字节数不含
    assert_eq!(sessions["bytes"], 5000);
    let cache = claude["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|part| part["part"] == "cache")
        .unwrap();
    assert_eq!(cache["safety"], "safe_to_clean");
}

/// `~/.cache` 里有下载的模型时，不能建议把它整个删掉，也不能把模型算进可以清理的空间。
#[test]
fn mixed_cache_folders_are_not_offered_as_a_whole() {
    let _lang = i18n::scope(Lang::Zh);
    let fixture = Fixture::new();
    let cache = fixture.path(".cache");
    for start in [None, Some(cache.as_path())] {
        let report = analysis::cleanup(&fixture, start, 50, 0).unwrap();
        let mut paths = Vec::new();
        let mut total = 0;
        for item in report["candidates"].as_array().unwrap() {
            assert_eq!(item["safety"], "safe_to_clean", "{item}");
            paths.push(PathBuf::from(item["path"].as_str().unwrap()));
            total += item["bytes"].as_u64().unwrap();
        }
        assert_eq!(report["reclaimable_bytes"], total);
        assert!(paths.contains(&fixture.path(".cache/pip")), "{paths:?}");
        assert!(
            !paths
                .iter()
                .any(|path| *path == cache || path.starts_with(cache.join("huggingface"))),
            "{paths:?}"
        );
    }
    let mixed = analysis::explain(&fixture, &cache).unwrap();
    assert_eq!(mixed["category"], "cache");
    assert_eq!(mixed["safety"], "caution");
    assert_eq!(mixed["not_cache_bytes"], 3000);
    let pure = analysis::explain(&fixture, &fixture.path(".cache/pip")).unwrap();
    assert_eq!(pure["safety"], "safe_to_clean");
    assert!(pure.get("not_cache_bytes").is_none());

    // 界面的详情面板用同一个数字提醒
    let index = fixture.scan.index();
    let snapshot = fixture.procs.snapshot();
    let details =
        |path: &Path| info(&index, &snapshot, fixture.scan.classifier(), None, path).unwrap();
    assert_eq!(details(&cache)["kept"], 3000);
    assert!(details(&fixture.path(".cache/pip")).get("kept").is_none());
}

#[test]
fn cargo_build_folders_are_recognized_by_their_content() {
    let fixture = Fixture::new();
    let category = |path: &str| {
        let found = analysis::explain(&fixture, &fixture.path(path)).unwrap();
        found["category"].as_str().unwrap().to_owned()
    };
    for path in ["work/rust/out", "work/rust/out/debug/app.o"] {
        assert_eq!(category(path), "cache", "{path}");
    }
    for path in [
        "work/rust",
        "work/rust/Cargo.toml",
        "work/plain/target",
        "work/plain/target/result.csv",
        "work/inplace",
        "work/inplace/src/main.rs",
    ] {
        assert_eq!(category(path), "user", "{path}");
    }
    let built = fixture.path("work/app/.claude/worktrees/w/target");
    let built = analysis::explain(&fixture, &built).unwrap();
    assert_eq!(built["category"], "cache");
    assert_eq!(built["agent"], "Claude Code");
    // 各级目录的合计跟着更新
    let index = fixture.scan.index();
    let total: u64 = index.root().category_sizes().iter().sum();
    assert_eq!(total, index.root().size());
    let cleanup = analysis::cleanup(&fixture, Some(&fixture.path("work/rust")), 9, 0).unwrap();
    assert_eq!(cleanup["reclaimable_bytes"], 7070);
}

#[test]
fn usage_can_start_inside_a_tool_folder_or_find_nothing() {
    let fixture = Fixture::new();
    let inside = analysis::agents(&fixture, Some(&fixture.path(".claude/projects"))).unwrap();
    assert_eq!(inside["bytes"], 5340);
    assert_eq!(inside["percent"], 100.0);
    let project = analysis::agents(&fixture, Some(&fixture.path("work"))).unwrap();
    assert_eq!(project["bytes"], 1680);
    assert!(analysis::agents(&fixture, Some(&fixture.path("missing"))).is_err());

    // 报告里只有存在 AI 工具的文件时才多出这一节
    let _lang = i18n::scope(Lang::Zh);
    let text = analysis::report_markdown(&fixture, None, 5).unwrap();
    assert!(text.contains("## AI 助手留下的文件"), "{text}");
    assert!(text.contains("| Codex |"), "{text}");
    let report = analysis::report_json(&fixture, Some(&fixture.path("work/app/.claude")), 5);
    assert_eq!(report.unwrap()["agents"]["bytes"], 1520);
}

#[test]
fn tree_and_details_name_the_tool() {
    let _lang = i18n::scope(Lang::Zh);
    let fixture = Fixture::new();
    let classifier = fixture.scan.classifier().clone();
    let index = fixture.scan.index();
    let snapshot = fixture.procs.snapshot();
    let tree = ViewCache::with_snapshot(snapshot.clone())
        .with_classifier(classifier.clone())
        .tree(&index, snapshot.clone(), &fixture.temp.0, 0.0, None, true)
        .unwrap();
    let names: Vec<_> = tools().map(|tool| tool.key).collect();
    let child = |node: &Value, name: &str| -> Value {
        node["ch"]
            .as_array()
            .unwrap()
            .iter()
            .find(|child| child["n"] == name)
            .unwrap_or_else(|| panic!("{name}"))
            .clone()
    };
    let tool = |node: &Value| node["ag"].as_u64().map(|index| names[index as usize]);
    let claude = child(&tree["tree"], ".claude");
    assert_eq!(tool(&claude), Some("claude-code"));
    // 和所在目录相同的文件不重复标
    assert_eq!(tool(&child(&claude, "settings.json")), None);
    let app = child(&child(&tree["tree"], "work"), "app");
    assert_eq!(tool(&app), None);
    assert_eq!(tool(&child(&app, "AGENTS.md")), Some("shared"));
    assert_eq!(tool(&child(&app, ".cursorrules")), Some("cursor"));
    assert_eq!(tool(&child(&app, "main.rs")), None);

    let detail = |relative: &str| {
        info(
            &index,
            &snapshot,
            &classifier,
            None,
            &fixture.path(relative),
        )
        .unwrap()
    };
    let session = detail(".claude/projects/app/one.jsonl");
    assert_eq!(session["agent"]["name"], "Claude Code");
    assert_eq!(session["agent"]["part"], "sessions");
    assert_eq!(session["kind"], "数据文件");
    assert_eq!(session["cls"], 7);
    let source = detail("work/app/main.rs");
    assert_eq!(source["kind"], "源代码");
    assert!(source.get("agent").is_none() && source.get("app").is_none());
}
