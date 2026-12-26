//! 固定的 Python 旧版输出；测试时只需 Rust，无需 Python 或本机数据库。
//!
//! 2.1 起新增了按名字识别的规则，结论会比旧版更具体。允许的改变逐条列在 [`IMPROVED`]，其余必须与旧版一致。

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use diskmap_core::classify::{CLASSES, Classifier, ClassifierOptions, DirClass};
use diskmap_core::i18n::{self, Lang, Text};
use diskmap_core::pkgdb::PkgDb;
use diskmap_core::platform::Os;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    schema_version: u8,
    case_columns: Vec<String>,
    expected_columns: [String; 2],
    reason_columns: [String; 2],
    reasons: Vec<[String; 2]>,
    classes: HashMap<String, serde_json::Value>,
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize)]
struct Scenario {
    name: String,
    os: String,
    env: HashMap<String, String>,
    homes: Vec<PathBuf>,
    files: HashMap<String, String>,
    backup: Vec<PathBuf>,
    app_dirs: HashMap<String, String>,
    swapfiles: Vec<PathBuf>,
    cases: Vec<Case>,
}

// 紧凑 JSON 的列顺序由顶层 case_columns 声明；保持命名字段便于测试调用与报错。
type CaseRow = (
    PathBuf,
    bool,
    PathBuf,
    String,
    PathBuf,
    Expected,
    Expected,
    Option<Expected>,
    Option<usize>,
    Expected,
    Vec<String>,
);

#[derive(Deserialize)]
#[serde(from = "CaseRow")]
struct Case {
    path: PathBuf,
    is_dir: bool,
    parent: PathBuf,
    name: String,
    scan_path: PathBuf,
    root: Expected,
    parent_class: Expected,
    dir: Option<Expected>,
    file: Option<usize>,
    explain: Expected,
}

impl From<CaseRow> for Case {
    fn from(row: CaseRow) -> Self {
        let (path, is_dir, parent, name, scan_path, root, parent_class, dir, file, explain, _tags) =
            row;
        Self {
            path,
            is_dir,
            parent,
            name,
            scan_path,
            root,
            parent_class,
            dir,
            file,
            explain,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(from = "(usize, usize)")]
struct Expected {
    category: usize,
    reason: usize,
}

impl From<(usize, usize)> for Expected {
    fn from((category, reason): (usize, usize)) -> Self {
        Self { category, reason }
    }
}

/// 2.1 有意改变的结论：旧版的英文原因、新类别、新的英文原因。
/// 除了另一个 Windows 系统里的日志，都只是把旧版归为“其他”的内容认得更具体；没有哪条会把旧版的
/// 系统、配置或个人文件改成可清理的缓存。
const IMPROVED: &[(&str, usize, &str)] = &[
    ("Drive root", 4, "Files on another drive"),
    (
        "Drive root",
        2,
        "Another Windows installation on this drive",
    ),
    ("Drive root", 0, "Virtual memory page file"),
    ("Drive root", 0, "Virtual memory swap file"),
    ("Drive root", 0, "Hibernation file"),
    ("Drive root", 5, "Recycle Bin"),
    (
        "Program data /var",
        6,
        "Container images and data (clean with docker system prune or similar, not by hand)",
    ),
    (
        "Application data (AppData)",
        2,
        "Programs installed for the current user",
    ),
    ("Log, temporary or backup file", 5, "Log or temporary file"),
    ("Cache folder", 3, "Offline data of websites"),
    ("Cache folder", 4, "Offline data of websites"),
    ("Cache folder", 6, "Offline data of websites"),
];

/// 旧版在任何位置都凭这些后缀算作可清理；2.1 只在应用数据里这样做，其余沿用所在文件夹的类别。
const SUFFIXES: &str = "Log, temporary or backup file";

/// 与旧版一致，或者属于 [`IMPROVED`]；后者计数，防止规则悄悄扩大范围。
struct Check<'a> {
    reasons: &'a [[String; 2]],
    improved: usize,
}

impl Check<'_> {
    fn same(&mut self, category: usize, reason: &Text, expected: &Expected, label: &str) {
        let [zh, en] = &self.reasons[expected.reason];
        let actual = reason.get(Lang::En);
        // 没下完的文件有了自己的说明，扩展名在 Linux 上也不再区分大小写
        if IMPROVED.contains(&(en, category, actual)) || actual == "Incomplete download" {
            self.improved += 1;
            return;
        }
        assert_eq!(category, expected.category, "{label}: category");
        assert_eq!(reason.get(Lang::Zh), zh, "{label}: zh");
        assert_eq!(actual, en, "{label}: en");
    }

    fn class(&mut self, c: &Classifier, actual: DirClass, expected: &Expected, label: &str) {
        self.same(actual.0.index(), c.reason(actual.1), expected, label);
    }
}

#[test]
fn every_rule_and_explanation_matches_legacy() {
    let fixture: Fixture = serde_json::from_str(include_str!("fixtures/classify/legacy.json"))
        .expect("有效的旧版 JSON");
    assert_eq!(fixture.schema_version, 2);
    assert_eq!(
        fixture.case_columns,
        [
            "path",
            "is_dir",
            "parent",
            "name",
            "scan_path",
            "root",
            "parent_class",
            "dir",
            "file",
            "explain",
            "tags"
        ]
    );
    assert_eq!(fixture.expected_columns, ["category", "reason"]);
    assert_eq!(fixture.reason_columns, ["zh", "en"]);
    for lang in [Lang::Zh, Lang::En] {
        let _guard = i18n::scope(lang);
        // 前七类与旧版相同，新类别加在末尾
        assert_eq!(
            serde_json::to_value(&CLASSES[..7]).expect("序列化类别"),
            fixture.classes[lang.code()]
        );
    }
    let mut count = 0;
    let mut approved_differences = 0;
    let mut kept_with_folder = 0;
    let mut check = Check {
        reasons: &fixture.reasons,
        improved: 0,
    };
    for scenario in fixture.scenarios {
        let os = match scenario.os.as_str() {
            "linux" => Os::Linux,
            "macos" => Os::Macos,
            "windows" => Os::Windows,
            other => panic!("未知系统：{other}"),
        };
        let mut db = PkgDb::new(os);
        for (path, owner) in scenario.files {
            db.insert_file(Path::new(&path), &owner);
        }
        for path in scenario.backup {
            db.insert_backup(&path);
        }
        for (path, name) in scenario.app_dirs {
            db.insert_app_dir(Path::new(&path), &name);
        }
        let c = Classifier::with_options(
            Some(Arc::new(db)),
            &scenario.swapfiles,
            ClassifierOptions {
                os,
                env: scenario.env,
                homes: Some(scenario.homes),
            },
        );
        for mut case in scenario.cases {
            count += 1;
            // T15 明确改为逐码元 simple uppercase；旧 lower() 会把 Kelvin 符号折叠为 k。
            // 保留旧版 fixture，只对以下五条受影响结果核验差异；继承系统类别的两条仍原样比较。
            if os == Os::Windows {
                match case.path.to_str().unwrap() {
                    "C:\\Users\\Bob\\.config\\Code\\Service WorKer"
                    | "C:\\data\\Service WorKer" => {
                        assert_eq!(case.root.category, 5);
                        assert_eq!(case.dir.as_ref().unwrap().category, 5);
                        assert_eq!(case.explain.category, 5);
                        case.root = case.parent_class.clone();
                        case.dir = Some(case.parent_class.clone());
                        case.explain = case.parent_class.clone();
                        approved_differences += 1;
                    }
                    "C:\\Users\\Bob\\download.baK"
                    | "C:\\data\\download.BAK"
                    | "C:\\data\\download.baK" => {
                        assert_eq!(case.file, Some(5));
                        assert_eq!(case.explain.category, 5);
                        case.file = Some(case.parent_class.category);
                        case.explain = case.parent_class.clone();
                        approved_differences += 1;
                    }
                    _ => {}
                }
            }
            let label = format!("{} {:?} is_dir={}", scenario.name, case.path, case.is_dir);
            check.class(
                &c,
                c.root_class(&case.path),
                &case.root,
                &format!("{label} root"),
            );
            let parent = c.root_class(&case.parent);
            check.class(&c, parent, &case.parent_class, &format!("{label} parent"));
            let ctx = c.enter_dir(parent, &case.parent);
            assert_eq!(ctx.class(), parent);
            if !case.is_dir
                && check.reasons[case.explain.reason][1] == SUFFIXES
                && c.file_class(&ctx, OsStr::new(&case.name)).index() != 5
            {
                case.file = Some(case.parent_class.category);
                case.explain = case.parent_class.clone();
                kept_with_folder += 1;
            }
            if let Some(expected) = &case.dir {
                check.class(
                    &c,
                    c.dir_class(&ctx, OsStr::new(&case.name), &case.scan_path),
                    expected,
                    &format!("{label} dir"),
                );
            }
            let (category, reason) = c.explain(&case.path, case.is_dir);
            check.same(
                category.index(),
                &reason,
                &case.explain,
                &format!("{label} explain"),
            );
            if let Some(expected) = case.file {
                let actual = c.file_class(&ctx, OsStr::new(&case.name));
                // 扫描时的类别必须与详情里解释的一致；解释已经和旧版核对过。
                assert_eq!(actual, category, "{label} file");
                assert!(
                    actual.index() == expected || case.explain.category == expected,
                    "{label} file"
                );
            }
            if !case.is_dir {
                assert_eq!(
                    c.explain_file(
                        parent,
                        Path::new(&case.parent),
                        OsStr::new(&case.name),
                        &case.scan_path
                    ),
                    (category, reason),
                    "{label} explain_file"
                );
            }
        }
    }
    assert_eq!(count, 1987, "改变样例时同时更新覆盖数量");
    assert_eq!(approved_differences, 5, "T15 与旧版的 Kelvin 符号差异");
    assert_eq!(kept_with_folder, 83, "不再仅凭后缀算作缓存的数量");
    assert_eq!(check.improved, 473, "2.1 比旧版更具体的结论数量");
}
