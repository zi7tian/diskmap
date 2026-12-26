//! 各 AI 工具在某个目录下留下了多少东西：按工具、再按用途汇总，附上能不能清理（2.1 新增）。

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Result;
use super::human;
use super::query::{Context, add_note, display, pct, safety};
use crate::classify::{Origin, Part, tool};
use crate::index::{Dir, DirId, FileId};
use crate::model::{Category, NCLS};

/// 某个工具某种用途的内容。
#[derive(Default)]
struct Usage {
    bytes: u64,
    files: u64,
    /// 其中最大的一处，界面可以跳过去。
    largest: Option<(u64, Place)>,
}

#[derive(Clone, Copy)]
enum Place {
    Dir(DirId),
    File(DirId, FileId),
}

impl Usage {
    fn add(&mut self, bytes: u64, files: u64) {
        self.bytes += bytes;
        self.files += files;
    }

    fn candidate(&mut self, bytes: u64, place: Place) {
        if self.largest.is_none_or(|(largest, _)| bytes > largest) {
            self.largest = Some((bytes, place));
        }
    }
}

type Usages = HashMap<Origin, Usage>;

impl Context<'_> {
    pub(super) fn agents(&self, path: Option<&Path>) -> Result<Value> {
        let root = self.dir(path)?;
        let usages = self.agent_usages(root);
        let dir = self.index.dir(root);
        let total: u64 = usages.values().map(|usage| usage.bytes).sum();
        let mut out = json!({
            "path": display(&dir.path()),
            "bytes": total,
            "size": human(total),
            "percent": pct(total, dir.size()),
            "tools": self.agent_tools(usages),
        });
        add_note(&mut out, self.progress);
        Ok(out)
    }

    /// 只看目录的分类结果，不逐个比较文件名；直接放在普通目录里的 `AGENTS.md`、`.claude.json` 之类
    /// 只在有 AI 或设置类文件的目录里找。
    fn agent_usages(&self, root: DirId) -> Usages {
        let mut usages = Usages::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let dir = self.index.dir(id);
            let origin = self.classifier.dir_origin(dir.class());
            let mut own = Own::of(dir);
            for child in dir.subdirs() {
                own.subtract(child);
                stack.push(child.id());
            }
            match origin {
                Some(origin) if origin.part != Part::Data && own.all(origin.part.category()) => {
                    usages.entry(origin).or_default().add(own.bytes, own.files);
                    if self.starts_here(dir, origin) {
                        usages
                            .entry(origin)
                            .or_default()
                            .candidate(dir.size(), Place::Dir(id));
                    }
                    continue;
                }
                // 工具目录里直接放的文件各有用途：设置、凭据、聊天数据库；会话目录里也可能有日志
                Some(_) => {}
                None if !own.has_named() => continue,
                None => {}
            }
            for file in dir.files() {
                if origin.is_none() && !NAMED.contains(&file.category()) {
                    continue;
                }
                if let Some(origin) = self.classifier.file_origin(dir.class(), file.name()) {
                    let usage = usages.entry(origin).or_default();
                    usage.add(file.size(), 1);
                    usage.candidate(file.size(), Place::File(id, file.id()));
                }
            }
            if let Some(origin) = origin
                && self.starts_here(dir, origin)
            {
                usages
                    .entry(origin)
                    .or_default()
                    .candidate(dir.size(), Place::Dir(id));
            }
        }
        // 只有空目录的用途不列出
        usages.retain(|_, usage| usage.bytes > 0 || usage.files > 0);
        usages
    }

    /// 这种用途从这个目录开始，而不是从上级继承来的。
    fn starts_here(&self, dir: Dir<'_>, origin: Origin) -> bool {
        dir.parent().is_none_or(|parent| {
            self.classifier.dir_origin(self.index.dir(parent).class()) != Some(origin)
        })
    }

    fn agent_tools(&self, usages: Usages) -> Vec<Value> {
        let mut tools: HashMap<u8, Vec<(Part, Usage)>> = HashMap::new();
        for (origin, usage) in usages {
            tools
                .entry(origin.tool)
                .or_default()
                .push((origin.part, usage));
        }
        let mut tools: Vec<_> = tools
            .into_iter()
            .map(|(index, mut parts)| {
                parts.sort_by_key(|(part, usage)| (Reverse(usage.bytes), *part));
                let bytes: u64 = parts.iter().map(|(_, usage)| usage.bytes).sum();
                (Reverse(bytes), index, parts)
            })
            .collect();
        tools.sort_by_key(|(bytes, index, _)| (*bytes, *index));
        tools
            .into_iter()
            .filter_map(|(Reverse(bytes), index, parts)| {
                let info = tool(index)?;
                let files: u64 = parts.iter().map(|(_, usage)| usage.files).sum();
                let cleanable: u64 = parts
                    .iter()
                    .filter(|(part, _)| part.category() == Category::Cache)
                    .map(|(_, usage)| usage.bytes)
                    .sum();
                Some(json!({
                    "agent": info.key,
                    "name": info.name,
                    "retired": info.retired,
                    "bytes": bytes,
                    "size": human(bytes),
                    "files": files,
                    "cleanable_bytes": cleanable,
                    "cleanable_size": human(cleanable),
                    "parts": parts
                        .into_iter()
                        .map(|(part, usage)| self.agent_part(part, usage))
                        .collect::<Vec<_>>(),
                }))
            })
            .collect()
    }

    fn agent_part(&self, part: Part, usage: Usage) -> Value {
        let mut out = json!({
            "part": part.key(),
            "label": part.label(),
            "bytes": usage.bytes,
            "size": human(usage.bytes),
            "files": usage.files,
            "category": part.category().key(),
        });
        let (mut in_use, mut path) = (0, PathBuf::new());
        match usage.largest {
            Some((_, Place::Dir(id))) => {
                path = self.index.dir_path(id);
                in_use = self.source.processes.dir_count(&path);
            }
            Some((_, Place::File(parent, id))) => {
                path = self.index.file_path(parent, id);
                in_use = usize::from(self.source.processes.lookup(&path).is_some());
            }
            None => {}
        }
        safety(&mut out, part.category(), in_use);
        if in_use > 0 {
            out["in_use_files"] = json!(in_use);
        }
        if !path.as_os_str().is_empty() {
            out["path"] = json!(display(&path));
        }
        out
    }
}

/// 不在工具目录里、单凭名字认出的文件可能属于的类别：`AGENTS.md`、`.claude.json`。
const NAMED: [Category; 2] = [Category::Agent, Category::Config];

/// 直接放在一个目录里的文件合计，由目录的累计值减去各子目录得到。
struct Own {
    bytes: u64,
    files: u64,
    sizes: [u64; NCLS],
}

impl Own {
    fn of(dir: Dir<'_>) -> Self {
        Self {
            bytes: dir.size(),
            files: dir.nfiles(),
            sizes: dir.category_sizes(),
        }
    }

    fn subtract(&mut self, child: Dir<'_>) {
        self.bytes -= child.size();
        self.files -= child.nfiles();
        for (own, inside) in self.sizes.iter_mut().zip(child.category_sizes()) {
            *own -= inside;
        }
    }

    /// 全部属于这一类，不需要逐个文件看。
    fn all(&self, category: Category) -> bool {
        self.sizes[category.index()] == self.bytes
    }

    fn has_named(&self) -> bool {
        NAMED
            .iter()
            .any(|category| self.sizes[category.index()] > 0)
    }
}
