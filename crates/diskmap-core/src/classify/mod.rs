//! 重要程度规则。固定路径的规则对应 legacy/backend/classify.py，2.1 起另有按名字识别的规则。
//!
//! 扫描器先调用 [`Classifier::root_class`]；每读一个目录调用 [`Classifier::enter_dir`]，
//! 再为子目录调用 [`Classifier::dir_class`]，为文件调用 [`Classifier::file_class`]。
//! 后两者不分配内存；文件分类只查文件名，不构造完整路径。分类器和目录上下文可以跨线程共享。
//!
//! 一个目录依次按这些规则判断，先匹配的生效：
//! 1. 完整路径（[`rules`]、[`places`]、已安装程序的目录、[`agents`] 的固定位置）；
//! 2. 版本库（`.git` 等）内部一律沿用上级，不再按名字判断；
//! 3. 上级目录规定的子项用途，例如 `.claude` 里的 `projects`、`steamapps` 里的 `shadercache`；
//! 4. 特殊位置（主目录、盘符根目录、`AppData\\Local`）的名字；
//! 5. 任何位置都认得的名字（[`names`]、[`agents`] 的文件夹名、[`CACHE_DIR_NAMES`]）；
//! 6. 沿用上级目录的类别。
//!
//! 扫描结束后，再用 [`Classifier::marked_class`] 认出要看目录内容才能确定的目录。
//!
//! 标成 [`Category::Cache`] 就是告诉用户可以清理，所以宁可少标：删掉以后得不回来的内容不能归为缓存。

mod agents;
mod build;
mod filetype;
mod homes;
mod names;
mod places;
mod rules;

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::i18n::Text;
use crate::model::Category;
use crate::pkgdb::PkgDb;
use crate::platform::Os;
use crate::platform::path::{cmp_names, cmp_path_key as compare_normalized, path_key as normalize};

pub use agents::{Origin, Part, ToolInfo, tool, tools};
pub use filetype::describe as file_type;
pub use rules::{CACHE_DIR_NAMES, CACHE_EXTS, CLASSES};

/// 图例及 `/api/meta` 的类别描述，JSON 字段与旧版 CLASSES 相同。
#[derive(Clone, Debug, Serialize)]
pub struct ClassInfo {
    pub id: u8,
    pub key: &'static str,
    pub label: Text,
    pub desc: Text,
}

/// 原因编号只在产生它的分类器内有效；目录节点不必重复保存文字。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReasonId(pub u32);

/// 一个目录的分类结果：类别和原因。
pub type DirClass = (Category, ReasonId);

type Rule = (Vec<u8>, DirClass);
type FileGroup = (Vec<u8>, Vec<Rule>);

const ROOT: ReasonId = ReasonId(0);
const DRIVE: ReasonId = ReasonId(1);
const HIDDEN: ReasonId = ReasonId(2);
const PERSONAL: ReasonId = ReasonId(3);
const CACHE_DIR: ReasonId = ReasonId(4);
const DOTFILE: ReasonId = ReasonId(5);
const REGISTRY: ReasonId = ReasonId(6);
const CACHE_FILE: ReasonId = ReasonId(7);
const SWAP: ReasonId = ReasonId(8);
const OTHER_DRIVE: ReasonId = ReasonId(9);
const UPDATER: ReasonId = ReasonId(10);
const PARTIAL: ReasonId = ReasonId(11);
const APP_CONFIG: ReasonId = ReasonId(12);
const CARGO_OUTPUT: ReasonId = ReasonId(13);

/// 一个原因附带的性质，与原因表同序。
#[derive(Clone, Copy, Debug, Default)]
struct Trait {
    /// 属于哪个 AI 工具、是什么用途。
    origin: Option<Origin>,
    /// 里面的名字不能当成本机的缓存或日志（容器镜像）。
    sealed: bool,
    /// 应用数据：里面的日志、崩溃报告和设置文件可以按名字认出来。
    app: bool,
}

/// 目录在规则里的特殊位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Plain,
    /// 某个用户的主目录。
    Home,
    /// Windows 的盘符根目录。
    Drive,
    /// 主目录下的 `AppData\\Local`。
    LocalData,
    /// 版本库的管理目录 [`names::REPOSITORIES`] 及其内部，不管它属于谁。
    Repository,
}

/// 按名字识别的目录规则。
#[derive(Clone, Debug)]
struct Named {
    name: Vec<u8>,
    /// `None` 表示沿用上级的类别，只换原因。
    category: Option<Category>,
    reason: ReasonId,
    when: names::When,
    /// 来自旧版的 [`CACHE_DIR_NAMES`]：主目录的直接子项不套用，缓存目录里仍套用。
    legacy: bool,
}

/// 某个原因的目录里各子项的规则；名字已规范化。
type Child = (ReasonId, Vec<u8>, DirClass);

/// 可注入的平台、环境变量、主目录。`homes: None` 才会读取用户数据库和目录。
#[derive(Clone, Debug)]
pub struct ClassifierOptions {
    pub os: Os,
    pub env: HashMap<String, String>,
    pub homes: Option<Vec<PathBuf>>,
}

impl Default for ClassifierOptions {
    fn default() -> Self {
        Self {
            os: Os::current(),
            env: std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
            homes: None,
        }
    }
}

impl ClassifierOptions {
    /// 确定性的空环境与空主目录列表；用于跨平台规则测试或显式配置。
    pub fn for_os(os: Os) -> Self {
        Self {
            os,
            env: HashMap::new(),
            homes: Some(Vec::new()),
        }
    }
}

/// 正在读取的目录；只保存类别、原因、两个小编号和特殊位置，不持有路径或分配堆内存。
#[derive(Clone, Debug)]
pub struct DirContext {
    class: DirClass,
    file_group: Option<u32>,
    package_dir: Option<u32>,
    place: Place,
}

impl DirContext {
    /// 这个目录本身的分类结果。
    pub fn class(&self) -> DirClass {
        self.class
    }
}

/// 不可变规则索引，可由所有扫描线程共享。
#[derive(Clone, Debug)]
pub struct Classifier {
    os: Os,
    pkgdb: Option<Arc<PkgDb>>,
    /// 系统盘，例如 `C:`；其他系统为空。
    system_drive: Vec<u8>,
    homes: Vec<Vec<u8>>,
    /// 各主目录的 `AppData\\Local`，只有 Windows 才有。
    local_data: Vec<Vec<u8>>,
    /// 程序各自建子目录存放数据的地方，用来说明一项应用数据属于哪个程序。
    app_bases: Vec<Vec<u8>>,
    dir_rules: Vec<Rule>,
    dir_names: Vec<Named>,
    drive_names: Vec<Rule>,
    file_groups: Vec<FileGroup>,
    file_names: Vec<Rule>,
    /// 完整名字和前缀两种子项规则，按原因编号分段；`child_ranges` 的下标就是原因编号。
    children: Vec<Child>,
    child_prefixes: Vec<Child>,
    child_ranges: Vec<[u32; 4]>,
    /// 各 AI 工具每种用途对应的类别和原因，下标与 [`agents::TOOLS`]、[`Part::ALL`] 一致。
    tool_parts: Vec<[DirClass; Part::ALL.len()]>,
    reasons: Vec<Text>,
    traits: Vec<Trait>,
}

impl Classifier {
    /// 当前系统的默认规则；软件包信息和正在使用的交换文件由调用方提供。
    pub fn new(pkgdb: Option<Arc<PkgDb>>, swapfiles: &[PathBuf]) -> Classifier {
        Self::with_options(pkgdb, swapfiles, ClassifierOptions::default())
    }

    /// 注入系统类型、环境及主目录，不采用宿主平台的路径解析语义。
    pub fn with_options(
        pkgdb: Option<Arc<PkgDb>>,
        swapfiles: &[PathBuf],
        options: ClassifierOptions,
    ) -> Classifier {
        build::classifier(pkgdb, swapfiles, options)
    }

    /// 从根目录逐级推导任意扫描起点的类别。重复分隔符被忽略，`.` 和 `..` 与旧版一样不折叠。
    pub fn root_class(&self, path: &Path) -> DirClass {
        self.root_bytes(path.as_os_str().as_encoded_bytes())
    }

    fn root_bytes(&self, path: &[u8]) -> DirClass {
        let path = if self.os == Os::Windows {
            std::borrow::Cow::Owned(
                path.iter()
                    .map(|&b| if b == b'/' { b'\\' } else { b })
                    .collect::<Vec<_>>(),
            )
        } else {
            std::borrow::Cow::Borrowed(path)
        };
        let drive = drive_end(self.os, &path);
        let mut cur = path[..drive].to_vec();
        cur.push(self.os.sep() as u8);
        let mut class = self
            .rule(&key(self.os, &cur))
            .unwrap_or_else(|| self.drive_class(&path[..drive]));
        for name in path[drive..]
            .split(|&b| b == self.os.sep() as u8)
            .filter(|s| !s.is_empty())
        {
            let place = self.place(&cur);
            if !ends_separator(self.os, &cur) {
                cur.push(self.os.sep() as u8);
            }
            cur.extend_from_slice(name);
            class = self.class_dir(class, place, name, &cur);
        }
        class
    }

    /// 没有固定规则的起点。系统盘根目录下的陌生目录多半是程序留下的；其他盘上的内容和 Linux 的 `/mnt`、
    /// macOS 的 `/Volumes` 一样，默认是用户自己放的。
    fn drive_class(&self, drive: &[u8]) -> DirClass {
        if self.os != Os::Windows {
            (Category::Other, ROOT)
        } else if drive.is_empty() || compare_normalized(self.os, &self.system_drive, drive).is_eq()
        {
            (Category::Other, DRIVE)
        } else {
            (Category::User, OTHER_DRIVE)
        }
    }

    /// 开始读取一个目录；定位该目录对应的文件规则和软件包文件表。
    pub fn enter_dir(&self, class: DirClass, path: &Path) -> DirContext {
        let bytes = path.as_os_str().as_encoded_bytes();
        DirContext {
            class,
            file_group: self.file_group(bytes),
            package_dir: self.pkgdb.as_ref().and_then(|db| db.directory_id(path)),
            place: self.place(bytes),
        }
    }

    /// 子目录分类。只借用名称和完整路径；包括 Windows 大小写折叠在内均不分配。
    pub fn dir_class(&self, parent: &DirContext, name: &OsStr, path: &Path) -> DirClass {
        self.class_dir(
            parent.class,
            parent.place,
            name.as_encoded_bytes(),
            path.as_os_str().as_encoded_bytes(),
        )
    }

    fn class_dir(&self, parent: DirClass, place: Place, name: &[u8], path: &[u8]) -> DirClass {
        if let Some(rule) = self.rule(path) {
            return rule;
        }
        if place == Place::Repository {
            return parent;
        }
        if let Some(rule) = self.child_rule(parent.1, name) {
            return rule;
        }
        let named = self.dir_name(name);
        match place {
            Place::Home => {
                // 主目录的直接子项都有自己的归类，不受主目录放在哪里影响
                return named
                    .filter(|rule| !rule.legacy)
                    .and_then(|rule| self.apply(rule, (Category::User, PERSONAL)))
                    .unwrap_or(if name.starts_with(b".") {
                        (Category::Other, HIDDEN)
                    } else {
                        (Category::User, PERSONAL)
                    });
            }
            Place::Drive => {
                if let Some(rule) = find_rule(self.os, &self.drive_names, name) {
                    return rule;
                }
            }
            Place::LocalData if ends_with(self.os, name, b"-updater") => {
                return (Category::Cache, UPDATER);
            }
            _ => {}
        }
        named
            .and_then(|rule| self.apply(rule, parent))
            .unwrap_or(parent)
    }

    /// 在给定的上级目录里套用一条名字规则；不适用时返回 `None`。
    fn apply(&self, rule: &Named, parent: DirClass) -> Option<DirClass> {
        let traits = self.traits_of(parent.1);
        let installed = matches!(parent.0, Category::Core | Category::System);
        let allowed = match rule.when {
            names::When::Installed => parent.0 != Category::Core,
            names::When::Open => !installed,
            names::When::AppData => traits.app,
        };
        if !allowed || traits.sealed {
            return None;
        }
        if parent.0 == Category::Cache && (!rule.legacy || traits.origin.is_some()) {
            // 缓存里的内容已经可以整体清理，不再细分，也不丢掉它属于哪个工具。
            return None;
        }
        let Some(category) = rule.category else {
            // 只换说明的规则不能盖掉所属工具。
            return traits.origin.is_none().then_some((parent.0, rule.reason));
        };
        if category == Category::Cache
            && let Some(origin) = traits.origin
        {
            return Some(self.part(origin.tool, Part::Cache));
        }
        Some((category, rule.reason))
    }

    /// 目录里有没有 [`Self::marked_class`] 认得的标志文件。先用它筛选，不需要路径。
    pub fn has_marker(&self, class: DirClass, has_file: impl Fn(&OsStr) -> bool) -> bool {
        matches!(class.0, Category::User | Category::Other | Category::Agent)
            && names::CARGO_OUTPUT
                .iter()
                .all(|name| has_file(OsStr::new(name)))
    }

    /// 有些目录单凭名字不能确定，要看里面的文件。cargo 的编译目录默认叫 `target`，也可以改名，
    /// 但总有它自己写下的两个文件。盘根目录、主目录和项目本身即使被设成编译目录也不算。
    pub fn marked_class(
        &self,
        class: DirClass,
        path: &Path,
        has_file: impl Fn(&OsStr) -> bool,
    ) -> DirClass {
        if !self.has_marker(class, &has_file)
            || has_file(OsStr::new("Cargo.toml"))
            || self.place(path.as_os_str().as_encoded_bytes()) != Place::Plain
        {
            return class;
        }
        match self.traits_of(class.1).origin {
            // AI 工具的工作副本里编译出来的内容
            Some(origin) => self.part(origin.tool, Part::Cache),
            None => (Category::Cache, CARGO_OUTPUT),
        }
    }

    /// 每个文件只查文件名；不分配、不拼接完整路径。
    pub fn file_class(&self, dir: &DirContext, name: &OsStr) -> Category {
        let bytes = name.as_encoded_bytes();
        if let Some(rule) = self.file_rule(dir.file_group, bytes) {
            return rule.0;
        }
        if let Some(info) = self
            .pkgdb
            .as_ref()
            .and_then(|db| db.lookup_in_dir(dir.package_dir?, name))
            && info.owner.is_some()
        {
            return package_class(dir.class.0, info.backup);
        }
        self.named_file(dir.class, dir.place, bytes).0
    }

    /// 没有固定路径规则、也不属于软件包的文件。扫描和解释共用，保证两边结论一致。
    fn named_file(&self, dir: DirClass, place: Place, name: &[u8]) -> DirClass {
        if place == Place::Repository {
            return dir;
        }
        if let Some(rule) = self.child_rule(dir.1, name) {
            return rule;
        }
        if inherits_file(dir.0) {
            return dir;
        }
        let traits = self.traits_of(dir.1);
        if traits.sealed {
            return dir;
        }
        if let Some(rule) = find_rule(self.os, &self.file_names, name) {
            return rule;
        }
        match place {
            Place::Home if name.starts_with(b".") => return (Category::Config, DOTFILE),
            Place::Home if self.os == Os::Windows && registry_file(name) => {
                return (Category::Config, REGISTRY);
            }
            Place::Drive => {
                if let Some(rule) = find_rule(self.os, &self.drive_names, name) {
                    return rule;
                }
            }
            _ => {}
        }
        let (part, class) = if ascii_ext_in(name, names::PARTIAL_EXTS) {
            (Part::Cache, (Category::Cache, PARTIAL))
        } else if (traits.app || traits.origin.is_some()) && self.cache_file(name) {
            (Part::Cache, (Category::Cache, CACHE_FILE))
        } else if traits.app && app_config(name) {
            (Part::Config, (Category::Config, APP_CONFIG))
        } else {
            return dir;
        };
        traits
            .origin
            .map_or(class, |origin| self.part(origin.tool, part))
    }

    /// 原因编号对应的双语文字。
    pub fn reason(&self, id: ReasonId) -> &Text {
        self.reasons.get(id.0 as usize).unwrap_or(&self.reasons[0])
    }

    /// 按编号排列的中英分类原因。
    pub fn reasons(&self) -> &[Text] {
        &self.reasons
    }

    /// 克隆当前分类器，登记存盘的原因文字，并按原表顺序返回它们在副本中的编号。
    pub fn clone_with_reasons(&self, reasons: &[Text]) -> (Self, Vec<ReasonId>) {
        let mut result = self.clone();
        let mut ids: HashMap<_, _> = self
            .reasons
            .iter()
            .enumerate()
            .map(|(i, reason)| (reason, ReasonId(i as u32)))
            .collect();
        let mapping = reasons
            .iter()
            .map(|reason| {
                *ids.entry(reason).or_insert_with(|| {
                    let id = ReasonId(result.reasons.len() as u32);
                    result.reasons.push(reason.clone());
                    result.traits.push(Trait::default());
                    id
                })
            })
            .collect();
        (result, mapping)
    }

    /// 解释任意文件或目录（可以分配），包含包名及包管理器登记的配置文件信息。
    pub fn explain(&self, path: &Path, is_dir: bool) -> (Category, Text) {
        if is_dir {
            let (category, reason) = self.root_class(path);
            return (category, self.reason(reason).clone());
        }
        let original = path.as_os_str().as_encoded_bytes();
        let normalized_separators: Vec<_>;
        let bytes = if self.os == Os::Windows {
            normalized_separators = original
                .iter()
                .map(|&b| if b == b'/' { b'\\' } else { b })
                .collect();
            normalized_separators.as_slice()
        } else {
            original
        };
        let (parent, name) = split_parent(self.os, bytes);
        self.explain_file_bytes(self.root_bytes(parent), parent, name, path)
    }

    /// 已知父目录类别时的文件解释，对应旧版 `explain_file`。
    pub fn explain_file(
        &self,
        dir: DirClass,
        parent: &Path,
        name: &OsStr,
        path: &Path,
    ) -> (Category, Text) {
        self.explain_file_bytes(
            dir,
            parent.as_os_str().as_encoded_bytes(),
            name.as_encoded_bytes(),
            path,
        )
    }

    fn explain_file_bytes(
        &self,
        dir: DirClass,
        parent: &[u8],
        name: &[u8],
        path: &Path,
    ) -> (Category, Text) {
        if let Some((category, reason)) = self.file_rule_path(path.as_os_str().as_encoded_bytes()) {
            return (category, self.reason(reason).clone());
        }
        if let Some(db) = &self.pkgdb
            && let Some(owner) = db.owner(path)
        {
            let category = package_class(dir.0, db.is_backup(path));
            let reason = match category {
                Category::Config => Text::owned(
                    format!("软件包 {owner} 的配置文件"),
                    format!("Configuration file of package {owner}"),
                ),
                Category::Core => Text::owned(
                    format!("由软件包 {owner} 安装 · {}", self.reason(dir.1).zh),
                    format!("Installed by package {owner} · {}", self.reason(dir.1).en),
                ),
                _ => Text::owned(
                    format!("由软件包 {owner} 安装"),
                    format!("Installed by package {owner}"),
                ),
            };
            return (category, reason);
        }
        let (category, reason) = self.named_file(dir, self.place(parent), name);
        (category, self.reason(reason).clone())
    }

    /// 一个目录属于哪个 AI 工具。
    pub fn dir_origin(&self, dir: DirClass) -> Option<Origin> {
        self.traits_of(dir.1).origin
    }

    /// 一个文件属于哪个 AI 工具：先看它自己的名字，再看所在目录。
    pub fn file_origin(&self, dir: DirClass, name: &OsStr) -> Option<Origin> {
        self.dir_origin(self.named_file(dir, Place::Plain, name.as_encoded_bytes()))
            .or_else(|| self.dir_origin(dir))
    }

    /// 应用数据属于哪个程序，由 `AppData\\Roaming`、`~/Library/Application Support` 等目录下的
    /// 文件夹名得出；不在这些位置时返回 `None`。
    pub fn app_name(&self, path: &Path, is_dir: bool) -> Option<String> {
        let path = path.to_str()?;
        let sep = |c: char| c == '/' || (self.os == Os::Windows && c == '\\');
        let after = |base: &[u8]| {
            // 基准目录已规范化，长度与原文可能不同，所以按组件数对齐，而不是按字节切。
            let depth = base
                .split(|&b| b == self.os.sep() as u8)
                .filter(|p| !p.is_empty());
            let mut parts = path.split(sep).filter(|p| !p.is_empty());
            for want in depth {
                if !compare_normalized(self.os, want, parts.next()?.as_bytes()).is_eq() {
                    return None;
                }
            }
            Some(parts.collect::<Vec<_>>())
        };
        let mut best: Option<(usize, Vec<&str>)> = None;
        for base in &self.app_bases {
            if let Some(rest) = after(base)
                && best
                    .as_ref()
                    .is_none_or(|(_, shorter)| rest.len() < shorter.len())
            {
                best = Some((base.len(), rest));
            }
        }
        let mut rest = match best {
            Some((_, rest)) => rest,
            // 主目录下的隐藏文件夹以程序命名
            None => {
                let rest = self.homes.iter().find_map(|home| after(home))?;
                if !rest.first()?.starts_with('.') {
                    return None;
                }
                rest
            }
        };
        if !is_dir {
            rest.pop();
        }
        let first = *rest.first()?;
        if first.eq_ignore_ascii_case("Temp") {
            return None;
        }
        let vendor = names::VENDORS
            .iter()
            .any(|vendor| first.eq_ignore_ascii_case(vendor));
        let name = match rest.get(1) {
            // 应用商店的包名形如 Microsoft.WindowsTerminal_8wekyb3d8bbwe
            Some(package) if first.eq_ignore_ascii_case("Packages") => {
                package.split('_').next().unwrap_or(package).to_owned()
            }
            Some(program) if first.eq_ignore_ascii_case("Programs") => (*program).to_owned(),
            Some(program) if vendor => format!("{first} {program}"),
            None if first.eq_ignore_ascii_case("Packages")
                || first.eq_ignore_ascii_case("Programs") =>
            {
                return None;
            }
            _ => first.trim_start_matches('.').to_owned(),
        };
        (!name.is_empty()).then_some(name)
    }

    fn rule(&self, path: &[u8]) -> Option<DirClass> {
        self.dir_rules
            .binary_search_by(|r| compare_normalized(self.os, &r.0, path))
            .ok()
            .map(|i| self.dir_rules[i].1)
    }

    fn place(&self, path: &[u8]) -> Place {
        let listed = |list: &[Vec<u8>]| {
            list.binary_search_by(|h| compare_normalized(self.os, h, path))
                .is_ok()
        };
        if listed(&self.homes) {
            return Place::Home;
        }
        if path.split(|&b| b == self.os.sep() as u8).any(|name| {
            names::REPOSITORIES
                .iter()
                .any(|own| name.eq_ignore_ascii_case(own.as_bytes()))
        }) {
            return Place::Repository;
        }
        if self.os != Os::Windows {
            return Place::Plain;
        }
        match path {
            [_, b':'] | [_, b':', b'\\' | b'/'] => Place::Drive,
            _ if listed(&self.local_data) => Place::LocalData,
            _ => Place::Plain,
        }
    }

    fn dir_name(&self, name: &[u8]) -> Option<&Named> {
        self.dir_names
            .binary_search_by(|rule| compare_normalized(self.os, &rule.name, name))
            .ok()
            .map(|i| &self.dir_names[i])
    }

    /// 上级目录规定的子项用途。大多数目录没有这种规则，查一次下标就返回。
    fn child_rule(&self, parent: ReasonId, name: &[u8]) -> Option<DirClass> {
        let [start, end, prefix_start, prefix_end] = *self.child_ranges.get(parent.0 as usize)?;
        let exact = &self.children[start as usize..end as usize];
        if let Ok(i) = exact.binary_search_by(|rule| compare_normalized(self.os, &rule.1, name)) {
            return Some(exact[i].2);
        }
        self.child_prefixes[prefix_start as usize..prefix_end as usize]
            .iter()
            .find(|rule| starts_with(self.os, name, &rule.1))
            .map(|rule| rule.2)
    }

    fn traits_of(&self, id: ReasonId) -> Trait {
        self.traits.get(id.0 as usize).copied().unwrap_or_default()
    }

    /// 某个 AI 工具某种用途的类别和原因。
    fn part(&self, tool: u8, part: Part) -> DirClass {
        self.tool_parts[tool as usize][part as usize]
    }

    fn file_group(&self, path: &[u8]) -> Option<u32> {
        // 与旧 join_path 相同：目录已有尾分隔符就直接接文件名，否则补一个。
        // 只在 enter_dir 发生分配；保留重复分隔符，不能把 /data//f 合并到 /data/f。
        if path.is_empty() || ends_separator(self.os, path) {
            self.file_group_prefix(path)
        } else {
            let mut prefix = path.to_vec();
            prefix.push(self.os.sep() as u8);
            self.file_group_prefix(&prefix)
        }
    }

    fn file_group_prefix(&self, prefix: &[u8]) -> Option<u32> {
        self.file_groups
            .binary_search_by(|r| compare_normalized(self.os, &r.0, prefix))
            .ok()
            .map(|i| i as u32)
    }

    fn file_rule_path(&self, path: &[u8]) -> Option<DirClass> {
        let (prefix, name) = split_prefix(self.os, path);
        self.file_rule(self.file_group_prefix(prefix), name)
    }

    fn file_rule(&self, group: Option<u32>, name: &[u8]) -> Option<DirClass> {
        let rules = &self.file_groups.get(group? as usize)?.1;
        rules
            .binary_search_by(|r| compare_normalized(self.os, &r.0, name))
            .ok()
            .map(|i| rules[i].1)
    }

    /// 日志和临时文件，包括轮换下来的 `LOG.old`、`app.log.old`。
    fn cache_file(&self, name: &[u8]) -> bool {
        let rotated = match name.len().checked_sub(4) {
            Some(end) if name[end..].eq_ignore_ascii_case(b".old") => Some(&name[..end]),
            _ => None,
        };
        if rotated.is_some_and(|name| name.eq_ignore_ascii_case(b"log")) {
            return true;
        }
        let name = rotated.unwrap_or(name);
        // 所有点后缀都从 ASCII 点开始；先切出完整后缀再按公共规则比较，
        // 避免 Unicode 映射改变字节长度时截断字符，也不为每个文件分配内存。
        let Some(dot) = name.iter().rposition(|&byte| byte == b'.') else {
            return false;
        };
        // LevelDB（Chromium 的本地存储、IndexedDB 等）把还没合并的数据写在 000003.log 这样的文件里，
        // 删掉会丢数据，不是日志。
        if dot == 6 && name[..dot].iter().all(u8::is_ascii_digit) {
            return false;
        }
        CACHE_EXTS
            .iter()
            .any(|ext| cmp_names(self.os, &name[dot..], ext.as_bytes()).is_eq())
    }
}

/// 在按规范化名字排好序的规则里查找。
fn find_rule(os: Os, rules: &[Rule], name: &[u8]) -> Option<DirClass> {
    rules
        .binary_search_by(|rule| compare_normalized(os, &rule.0, name))
        .ok()
        .map(|i| rules[i].1)
}

/// 名字以规范化的前缀开头。前缀都是 ASCII，按同样的字节数截取即可。
fn starts_with(os: Os, name: &[u8], prefix: &[u8]) -> bool {
    name.get(..prefix.len())
        .is_some_and(|head| compare_normalized(os, prefix, head).is_eq())
}

/// 名字以 ASCII 后缀结尾，且前面还有内容。
fn ends_with(os: Os, name: &[u8], suffix: &[u8]) -> bool {
    name.len() > suffix.len() && cmp_names(os, &name[name.len() - suffix.len()..], suffix).is_eq()
}

/// 扩展名在列表里，不区分大小写；列表为小写且已排序。
fn ascii_ext_in(name: &[u8], list: &[&str]) -> bool {
    filetype::extension(name).is_some_and(|ext| ascii_in(ext, list))
}

fn ascii_in(text: &[u8], list: &[&str]) -> bool {
    let mut lower = [0; 32];
    let Some(lower) = lower.get_mut(..text.len()) else {
        return false;
    };
    lower.copy_from_slice(text);
    lower.make_ascii_lowercase();
    list.binary_search_by(|item| item.as_bytes().cmp(lower))
        .is_ok()
}

/// 应用数据里的设置文件。
fn app_config(name: &[u8]) -> bool {
    ascii_ext_in(name, names::CONFIG_EXTS) || ascii_in(name, names::CONFIG_NAMES)
}

fn package_class(parent: Category, backup: bool) -> Category {
    if parent == Category::Config || backup {
        Category::Config
    } else if parent == Category::Core {
        Category::Core
    } else {
        Category::System
    }
}

fn inherits_file(class: Category) -> bool {
    class <= Category::Config || class == Category::Cache
}

fn registry_file(input: &[u8]) -> bool {
    input
        .iter()
        .position(|&byte| byte == b'.')
        .is_some_and(|dot| cmp_names(Os::Windows, &input[..dot], b"ntuser").is_eq())
}

fn ends_separator(os: Os, path: &[u8]) -> bool {
    path.last()
        .is_some_and(|&b| b == os.sep() as u8 || (os == Os::Windows && b == b'/'))
}

fn key(os: Os, bytes: &[u8]) -> Vec<u8> {
    let mut key = normalize(os, bytes);
    if os == Os::Windows {
        let characters = std::str::from_utf8(&key).map_or(key.len(), |s| s.chars().count());
        if characters > 3 {
            while key.last() == Some(&b'\\') {
                key.pop();
            }
        }
    } else {
        while key.last() == Some(&b'/') {
            key.pop();
        }
        if key.is_empty() {
            key.push(b'/');
        }
    }
    key
}

/// `ntpath.splitdrive` 的驱动器与 UNC 前缀；不借用宿主系统的 Path 语义。
fn drive_end(os: Os, path: &[u8]) -> usize {
    if os != Os::Windows {
        return 0;
    }
    if path.starts_with(b"\\\\") {
        let start = if path
            .get(..8)
            .is_some_and(|s| cmp_names(os, s, b"\\\\?\\UNC\\").is_eq())
        {
            8
        } else {
            2
        };
        let Some(first) = path[start..]
            .iter()
            .position(|&b| b == b'\\')
            .map(|i| start + i)
        else {
            return path.len();
        };
        return path[first + 1..]
            .iter()
            .position(|&b| b == b'\\')
            .map(|i| first + 1 + i)
            .unwrap_or(path.len());
    }
    // Python 按字符判断第二个字符是否为冒号，注入测试中的非 ASCII 盘符也照此处理。
    if let Some(colon) = path.iter().position(|&b| b == b':')
        && (colon == 1 || std::str::from_utf8(&path[..colon]).is_ok_and(|s| s.chars().count() == 1))
    {
        colon + 1
    } else {
        0
    }
}

/// 保留完整目录前缀；用于按原始文件路径构造索引，与 dirname 的去尾分隔符不同。
fn split_prefix(os: Os, path: &[u8]) -> (&[u8], &[u8]) {
    let end = path
        .iter()
        .rposition(|&b| b == os.sep() as u8 || (os == Os::Windows && b == b'/'))
        .map_or(0, |i| i + 1);
    (&path[..end], &path[end..])
}

fn split_parent(os: Os, path: &[u8]) -> (&[u8], &[u8]) {
    let drive = drive_end(os, path);
    let end = path[drive..]
        .iter()
        .rposition(|&b| b == os.sep() as u8)
        .map(|i| drive + i + 1)
        .unwrap_or(drive);
    let mut head = end;
    if path[drive..end].iter().any(|&b| b != os.sep() as u8) {
        while head > drive && path[head - 1] == os.sep() as u8 {
            head -= 1;
        }
    }
    (&path[..head], &path[end..])
}

#[cfg(test)]
mod tests;
