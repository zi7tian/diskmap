//! 把各张规则表整理成 [`Classifier`] 使用的有序索引；只在建立分类器时运行。

use super::agents::{TOOLS, applies};
use super::*;

pub(super) fn classifier(
    pkgdb: Option<Arc<PkgDb>>,
    swapfiles: &[PathBuf],
    options: ClassifierOptions,
) -> Classifier {
    let discovered = options
        .homes
        .unwrap_or_else(|| homes::discover(options.os, &options.env));
    let os = options.os;
    let mut homes: Vec<_> = discovered
        .iter()
        .map(|p| key(os, p.as_os_str().as_encoded_bytes()))
        .collect();
    homes.sort();
    homes.dedup();
    let sd = options
        .env
        .get("SystemDrive")
        .map(String::as_str)
        .unwrap_or("C:");
    let mut b = Builder {
        c: Classifier {
            os,
            pkgdb,
            system_drive: if os == Os::Windows {
                normalize(os, sd.as_bytes())
            } else {
                Vec::new()
            },
            homes,
            local_data: Vec::new(),
            app_bases: Vec::new(),
            dir_rules: Vec::new(),
            dir_names: Vec::new(),
            drive_names: Vec::new(),
            file_groups: Vec::new(),
            file_names: Vec::new(),
            children: Vec::new(),
            child_prefixes: Vec::new(),
            child_ranges: Vec::new(),
            tool_parts: Vec::new(),
            reasons: Vec::new(),
            traits: Vec::new(),
        },
        ids: HashMap::new(),
        dirs: HashMap::new(),
        files: HashMap::new(),
    };
    // 顺序与上面的 ROOT、DRIVE 等常量一致
    for (reason, app) in [
        (Text::new("根目录", "Root folder"), false),
        (Text::new("磁盘根目录", "Drive root"), false),
        (
            Text::new(
                "应用数据（主目录下的隐藏文件夹）",
                "Application data (hidden folder in the home folder)",
            ),
            true,
        ),
        (
            Text::new(
                "用户主目录中的个人文件",
                "Personal files in the home folder",
            ),
            false,
        ),
        (Text::new("缓存文件夹", "Cache folder"), false),
        (
            Text::new(
                "主目录下的点文件（通常是配置）",
                "Dotfile in the home folder (usually settings)",
            ),
            false,
        ),
        (Text::new("用户注册表文件", "User registry file"), false),
        (Text::new("日志或临时文件", "Log or temporary file"), false),
        (
            Text::new("交换文件（虚拟内存）", "Swap file (virtual memory)"),
            false,
        ),
        (
            Text::new("其他磁盘上的文件", "Files on another drive"),
            false,
        ),
        (
            Text::new(
                "程序自动更新时下载的安装包",
                "Installers downloaded by automatic updates",
            ),
            false,
        ),
        (Text::new("没有下载完的文件", "Incomplete download"), false),
        (
            Text::new("应用的设置文件", "Settings file of an app"),
            false,
        ),
        (
            Text::new(
                "Rust 的编译输出（用 cargo clean 清理，下次编译会重新生成）",
                "Rust build output (cargo clean removes it; the next build recreates it)",
            ),
            false,
        ),
    ] {
        let id = b.intern(reason);
        b.c.traits[id.0 as usize].app = app;
    }
    debug_assert_eq!(b.c.reasons.len(), CARGO_OUTPUT.0 as usize + 1);

    let (dir_specs, file_specs, home_specs) = match os {
        Os::Linux => (rules::LINUX_DIRS, rules::LINUX_FILES, rules::LINUX_HOME),
        Os::Macos => (rules::MAC_DIRS, &[][..], rules::MAC_HOME),
        Os::Windows => (rules::WIN_DIRS, rules::WIN_FILES, rules::WIN_HOME),
    };
    let substitutions = [
        ("{SD}", sd.to_string()),
        (
            "{SR}",
            env_or(&options.env, "SystemRoot", &format!("{sd}\\Windows")),
        ),
        (
            "{PF86}",
            env_or(
                &options.env,
                "ProgramFiles(x86)",
                &format!("{sd}\\Program Files (x86)"),
            ),
        ),
        (
            "{PF}",
            env_or(
                &options.env,
                "ProgramFiles",
                &format!("{sd}\\Program Files"),
            ),
        ),
        (
            "{PD}",
            env_or(&options.env, "ProgramData", &format!("{sd}\\ProgramData")),
        ),
    ];
    let absolute = |path: &str| {
        let mut path = path.to_string();
        if os == Os::Windows {
            for (from, to) in &substitutions {
                path = path.replace(from, to);
            }
        }
        key(os, path.as_bytes())
    };
    for (path, category, reason) in dir_specs {
        b.dir(absolute(path), *category, reason);
    }
    for (path, category, reason) in places::on(places::SYSTEM, os) {
        b.dir(absolute(path), category, reason);
    }
    for (path, category, reason) in file_specs {
        let id = b.intern(reason.clone());
        b.files.insert(absolute(path), (*category, id));
    }
    if os == Os::Windows {
        for (name, category, reason) in names::SYSTEM_DRIVE_ROOT {
            let path = absolute(&format!("{{SD}}\\{name}"));
            b.dir(path, *category, reason);
        }
    }
    for base in app_bases(os) {
        b.c.app_bases.push(absolute(base));
    }
    for home in &discovered {
        let below = |relative: &str| below(os, home, relative);
        for (path, category, reason) in rules::COMMON_HOME.iter().chain(home_specs) {
            b.dir(below(path), *category, reason);
        }
        for (path, category, reason) in places::on(places::HOME, os) {
            b.dir(below(path), category, reason);
        }
        for base in app_homes(os) {
            b.c.app_bases.push(below(base));
        }
        if os == Os::Windows {
            b.c.local_data.push(below("AppData/Local"));
        }
    }
    // `~/` 开头的路径展开到每个主目录，其余按系统目录处理。
    let expand = |paths: &[&str]| -> Vec<Vec<u8>> {
        paths
            .iter()
            .flat_map(|path| match path.strip_prefix("~/") {
                Some(relative) => discovered
                    .iter()
                    .map(|home| below(os, home, relative))
                    .collect(),
                None => vec![absolute(path)],
            })
            .collect()
    };
    let packages = match os {
        Os::Windows => expand(&["~/AppData/Local/Packages"]),
        _ => Vec::new(),
    };
    b.agents(&discovered, &expand(temporary(os)), &packages);
    b.names();
    b.containers(&discovered);
    for path in expand(app_data(os)) {
        b.mark(&path, |traits| traits.app = true);
    }
    for path in swapfiles {
        b.files.insert(
            key(os, path.as_os_str().as_encoded_bytes()),
            (Category::Core, SWAP),
        );
    }
    if let Some(db) = b.c.pkgdb.clone() {
        for (path, name) in db.app_dirs() {
            let path = key(os, path.as_os_str().as_encoded_bytes());
            if !b.dirs.contains_key(&path) {
                b.dir(
                    path,
                    Category::System,
                    &Text::owned(
                        format!("已安装的程序：{name}"),
                        format!("Installed program: {name}"),
                    ),
                );
            }
        }
    }
    b.finish()
}

struct Builder {
    c: Classifier,
    ids: HashMap<Text, ReasonId>,
    dirs: HashMap<Vec<u8>, DirClass>,
    files: HashMap<Vec<u8>, DirClass>,
}

impl Builder {
    fn intern(&mut self, reason: Text) -> ReasonId {
        if let Some(&id) = self.ids.get(&reason) {
            return id;
        }
        let id = ReasonId(self.c.reasons.len() as u32);
        self.c.reasons.push(reason.clone());
        self.c.traits.push(Trait::default());
        self.ids.insert(reason, id);
        id
    }

    fn dir(&mut self, path: Vec<u8>, category: Category, reason: &Text) {
        let id = self.intern(reason.clone());
        self.dirs.insert(path, (category, id));
    }

    /// 给已经登记的目录的原因加上性质；这个系统没有该目录时忽略。
    fn mark(&mut self, path: &[u8], change: impl Fn(&mut Trait)) {
        if let Some(&(_, id)) = self.dirs.get(path) {
            change(&mut self.c.traits[id.0 as usize]);
        }
    }

    /// 某个原因的目录里一个子项的规则，名字以 `*` 结尾表示前缀。
    fn child(&mut self, parent: ReasonId, name: &str, class: DirClass) {
        let (list, name) = match name.strip_suffix('*') {
            Some(prefix) => (&mut self.c.child_prefixes, prefix),
            None => (&mut self.c.children, name),
        };
        list.push((parent, normalize(self.c.os, name.as_bytes()), class));
    }

    /// [`names`] 里的规则和旧版的缓存目录名。先登记的优先，所以要在 [`Self::agents`] 之后调用。
    fn names(&mut self) {
        let os = self.c.os;
        for (name, category, reason, when) in names::DIR_NAMES {
            let id = self.intern(reason.clone());
            self.c.dir_names.push(Named {
                name: normalize(os, name.as_bytes()),
                category: *category,
                reason: id,
                when: *when,
                legacy: false,
            });
        }
        for name in CACHE_DIR_NAMES {
            self.c.dir_names.push(Named {
                name: normalize(os, name.as_bytes()),
                category: Some(Category::Cache),
                reason: CACHE_DIR,
                when: names::When::Open,
                legacy: true,
            });
        }
        for (parent, children) in [
            (names::STEAM_LIBRARY, names::STEAM),
            (names::SITE_DATA, names::SITE_CACHES),
        ] {
            let parent = self.intern(parent);
            for (name, category, reason) in children {
                let class = (*category, self.intern(reason.clone()));
                self.child(parent, name, class);
            }
        }
        if os == Os::Windows {
            for (name, category, reason) in names::DRIVE_ROOT {
                let class = (*category, self.intern(reason.clone()));
                self.c
                    .drive_names
                    .push((normalize(os, name.as_bytes()), class));
            }
            let installed = self.intern(names::INSTALLED_AT_ROOT_REASON);
            for name in names::INSTALLED_AT_ROOT {
                self.c.drive_names.push((
                    normalize(os, name.as_bytes()),
                    (Category::System, installed),
                ));
            }
        }
        for (name, category, reason) in names::FILE_NAMES {
            let class = (*category, self.intern(reason.clone()));
            self.c
                .file_names
                .push((normalize(os, name.as_bytes()), class));
        }
    }

    fn agents(&mut self, homes: &[PathBuf], temporary: &[Vec<u8>], packages: &[Vec<u8>]) {
        let os = self.c.os;
        let reasons = |dirs: &HashMap<Vec<u8>, DirClass>, paths: &[Vec<u8>]| {
            let mut ids: Vec<_> = paths
                .iter()
                .filter_map(|path| dirs.get(path).map(|class| class.1))
                .collect();
            ids.sort_unstable_by_key(|id| id.0);
            ids.dedup();
            ids
        };
        let temporary = reasons(&self.dirs, temporary);
        let packages = reasons(&self.dirs, packages);
        for (index, tool) in TOOLS.iter().enumerate() {
            let parts = Part::ALL.map(|part| {
                let id = self.intern(part.reason(tool));
                self.c.traits[id.0 as usize] = Trait {
                    origin: Some(Origin {
                        tool: index as u8,
                        part,
                    }),
                    sealed: false,
                    app: part == Part::Data,
                };
                (part.category(), id)
            });
            self.c.tool_parts.push(parts);
            let class = |part: Part| parts[part as usize];
            for (name, part) in tool.dirs {
                self.c.dir_names.push(Named {
                    name: normalize(os, name.as_bytes()),
                    category: Some(part.category()),
                    reason: class(*part).1,
                    when: names::When::Open,
                    legacy: false,
                });
            }
            for (name, part) in tool.files {
                self.c
                    .file_names
                    .push((normalize(os, name.as_bytes()), class(*part)));
            }
            for (_, path, part) in tool.home.iter().filter(|rule| applies(rule.0, os)) {
                for home in homes {
                    self.dirs.insert(below(os, home, path), class(*part));
                }
            }
            for (name, part) in tool.inside {
                self.child(class(Part::Data).1, name, class(*part));
            }
            for (name, part) in tool.in_sessions {
                self.child(class(Part::Sessions).1, name, class(*part));
            }
            for name in tool.temp {
                for &id in &temporary {
                    self.child(id, name, class(Part::Temp));
                }
            }
            for name in tool.packages {
                for &id in &packages {
                    self.child(id, &format!("{name}*"), class(Part::Data));
                }
            }
        }
    }

    fn containers(&mut self, homes: &[PathBuf]) {
        let os = self.c.os;
        for path in names::CONTAINERS {
            let paths: Vec<_> = match path.strip_prefix("~/") {
                Some(relative) => homes.iter().map(|home| below(os, home, relative)).collect(),
                None if os == Os::Linux => vec![key(os, path.as_bytes())],
                None => continue,
            };
            for path in paths {
                self.dir(path.clone(), Category::Other, &names::CONTAINER_REASON);
                self.mark(&path, |traits| traits.sealed = true);
            }
        }
    }

    fn finish(self) -> Classifier {
        let Self {
            mut c, dirs, files, ..
        } = self;
        let os = c.os;
        c.dir_rules = dirs.into_iter().collect();
        c.dir_rules.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut groups: HashMap<Vec<u8>, Vec<Rule>> = HashMap::new();
        for (path, rule) in files {
            let (parent, name) = split_prefix(os, &path);
            groups
                .entry(parent.to_vec())
                .or_default()
                .push((name.to_vec(), rule));
        }
        c.file_groups = groups.into_iter().collect();
        c.file_groups.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        for (_, rules) in &mut c.file_groups {
            rules.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        }
        for paths in [&mut c.homes, &mut c.local_data, &mut c.app_bases] {
            paths.sort_unstable();
            paths.dedup();
        }
        // 稳定排序后去重，同名规则保留先登记的那一条；Windows 上只差大小写的名字也在这里合并。
        c.dir_names.sort_by(|a, b| a.name.cmp(&b.name));
        c.dir_names.dedup_by(|b, a| a.name == b.name);
        for rules in [&mut c.drive_names, &mut c.file_names] {
            rules.sort_by(|a, b| a.0.cmp(&b.0));
            rules.dedup_by(|b, a| a.0 == b.0);
        }
        let by_parent = |a: &Child, b: &Child| (a.0.0, &a.1).cmp(&(b.0.0, &b.1));
        c.children.sort_by(by_parent);
        c.children.dedup_by(|b, a| a.0 == b.0 && a.1 == b.1);
        c.child_prefixes.sort_by(by_parent);
        let range = |rules: &[Child], id: u32| {
            [
                rules.partition_point(|rule| rule.0.0 < id) as u32,
                rules.partition_point(|rule| rule.0.0 <= id) as u32,
            ]
        };
        c.child_ranges = (0..c.reasons.len() as u32)
            .map(|id| {
                let [start, end] = range(&c.children, id);
                let [prefix_start, prefix_end] = range(&c.child_prefixes, id);
                [start, end, prefix_start, prefix_end]
            })
            .collect();
        c
    }
}

/// 主目录下的相对路径，`relative` 用 `/` 分隔。
fn below(os: Os, home: &Path, relative: &str) -> Vec<u8> {
    let mut path = home.as_os_str().as_encoded_bytes().to_vec();
    if !path.is_empty() && !ends_separator(os, &path) {
        path.push(os.sep() as u8);
    }
    path.extend(
        relative
            .bytes()
            .map(|b| if b == b'/' { os.sep() as u8 } else { b }),
    );
    key(os, &path)
}

fn env_or(env: &HashMap<String, String>, name: &str, fallback: &str) -> String {
    env.get(name)
        .filter(|s| !s.is_empty())
        .map(String::as_str)
        .unwrap_or(fallback)
        .to_string()
}

/// 程序各自建子目录存放数据的系统级目录。
fn app_bases(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &["{PD}"],
        Os::Macos => &["/Library/Application Support", "/Library/Caches"],
        Os::Linux => &["/var/lib", "/var/cache"],
    }
}

/// 同上，主目录下的相对路径。
fn app_homes(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &[
            "AppData/Local",
            "AppData/LocalLow",
            "AppData/Roaming",
            ".config",
            ".cache",
        ],
        Os::Macos => &[
            "Library/Application Support",
            "Library/Caches",
            "Library/Containers",
            "Library/Group Containers",
            "Library/Logs",
            ".config",
            ".cache",
            ".local/share",
        ],
        Os::Linux => &[
            ".cache",
            ".config",
            ".local/share",
            ".local/state",
            ".var/app",
        ],
    }
}

/// 桌面程序存放数据的目录：里面的日志、崩溃报告和设置文件可以按名字认出来。不含 `/var/lib`，
/// 服务器程序的 `logs` 可能就是数据本身（例如 Kafka）。
fn app_data(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &["~/AppData", "~/AppData/Local/Packages", "{PD}"],
        Os::Macos => &[
            "~/Library",
            "~/Library/Application Support",
            "~/Library/Containers",
            "~/Library/Group Containers",
            "/Library/Application Support",
        ],
        Os::Linux => &["~/.local", "~/.local/state", "~/.var"],
    }
}

/// 系统临时目录。
fn temporary(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &["~/AppData/Local/Temp", "{SR}\\Temp"],
        Os::Macos => &["/private/tmp", "/private/var/tmp", "/private/var/folders"],
        Os::Linux => &["/tmp", "/var/tmp"],
    }
}
