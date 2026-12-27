use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::format::SizeMode;

/// Compact node index into [`ScanTree::nodes`].
pub type NodeId = u32;

/// Semantic file categories used for color coding and breakdown charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileCategory {
    Video,
    Audio,
    Image,
    Archive,
    Document,
    Code,
    Executable,
    Database,
    DiskImage,
    Font,
    Other,
}

impl FileCategory {
    pub const ALL: [FileCategory; 11] = [
        FileCategory::Video,
        FileCategory::Image,
        FileCategory::Archive,
        FileCategory::DiskImage,
        FileCategory::Audio,
        FileCategory::Code,
        FileCategory::Document,
        FileCategory::Executable,
        FileCategory::Database,
        FileCategory::Font,
        FileCategory::Other,
    ];

    /// Classify a lowercase file extension (without leading dot).
    pub fn from_extension(ext: &str) -> Self {
        match ext {
            "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg"
            | "3gp" | "ts" | "m2ts" | "vob" | "ogv" => Self::Video,

            "mp3" | "flac" | "wav" | "aac" | "ogg" | "opus" | "m4a" | "wma" | "aiff" | "alac"
            | "mid" | "midi" => Self::Audio,

            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "tiff" | "tif" | "svg" | "ico"
            | "heic" | "heif" | "avif" | "raw" | "cr2" | "nef" | "arw" | "dng" | "psd" | "xcf" => {
                Self::Image
            }

            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "lz4" | "lzma"
            | "cab" | "deb" | "rpm" | "apk" | "jar" | "war" | "whl" | "nupkg" | "crate" => {
                Self::Archive
            }

            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "rtf" | "txt" | "md" | "markdown" | "epub" | "mobi" | "csv" | "tsv" | "tex"
            | "org" => Self::Document,

            "rs" | "py" | "js" | "jsx" | "mjs" | "cjs" | "tsx" | "c" | "h" | "cpp" | "cc"
            | "cxx" | "hpp" | "go" | "java" | "kt" | "kts" | "swift" | "cs" | "rb" | "php"
            | "sh" | "bash" | "zsh" | "fish" | "ps1" | "lua" | "zig" | "nim" | "el" | "clj"
            | "hs" | "ml" | "scala" | "r" | "html" | "htm" | "css" | "scss" | "sass" | "less"
            | "json" | "yaml" | "yml" | "toml" | "xml" | "ini" | "cfg" | "conf" | "lock"
            | "nix" | "cmake" | "makefile" | "gradle" => Self::Code,

            "exe" | "dll" | "so" | "dylib" | "msi" | "appimage" | "bin" | "elf" | "o" | "a"
            | "lib" | "rlib" | "pdb" | "wasm" | "class" | "pyc" | "sys" | "drv" | "com" => {
                Self::Executable
            }

            "db" | "sqlite" | "sqlite3" | "mdb" | "accdb" | "sql" | "parquet" | "arrow" | "ldb"
            | "sst" | "wal" | "ibd" | "frm" | "bson" | "rdb" | "dump" | "bak" | "log" => {
                Self::Database
            }

            "iso" | "img" | "dmg" | "vhd" | "vhdx" | "vmdk" | "vdi" | "qcow2" | "ova" | "ovf"
            | "binimg" | "nrg" | "wim" | "esd" | "swm" => Self::DiskImage,

            "ttf" | "otf" | "woff" | "woff2" | "eot" | "fon" | "bdf" | "pcf" => Self::Font,

            _ => Self::Other,
        }
    }
}

/// Interned lowercase extension table so millions of files don't allocate duplicate strings.
#[derive(Debug, Clone, Default)]
pub struct ExtensionTable {
    strings: Vec<Box<str>>,
    categories: Vec<FileCategory>,
    lookup: HashMap<String, u16>,
}

impl ExtensionTable {
    pub fn new() -> Self {
        let mut t = Self::default();
        // Index 0 = no extension / directory
        t.strings.push(Box::from(""));
        t.categories.push(FileCategory::Other);
        t
    }

    pub fn intern(&mut self, raw_ext: &str) -> u16 {
        if raw_ext.is_empty() {
            return 0;
        }
        let lower = raw_ext.to_ascii_lowercase();
        if let Some(&id) = self.lookup.get(&lower) {
            return id;
        }
        if self.strings.len() >= u16::MAX as usize {
            return 0;
        }
        let id = self.strings.len() as u16;
        let cat = FileCategory::from_extension(&lower);
        self.strings.push(lower.clone().into_boxed_str());
        self.categories.push(cat);
        self.lookup.insert(lower, id);
        id
    }

    #[inline]
    pub fn get(&self, id: u16) -> &str {
        self.strings
            .get(id as usize)
            .map(|s| s.as_ref())
            .unwrap_or("")
    }

    #[inline]
    pub fn category(&self, id: u16) -> FileCategory {
        self.categories
            .get(id as usize)
            .copied()
            .unwrap_or(FileCategory::Other)
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}

/// A single file or directory node in the arena tree.
#[derive(Debug, Clone)]
pub struct Node {
    pub name: Box<str>,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub modified: Option<i64>,
    pub ext_id: u16,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub is_hidden: bool,
    pub is_hardlink_dup: bool,
    pub removed: bool,
}

impl Node {
    #[inline]
    pub fn size(&self, mode: SizeMode) -> u64 {
        match mode {
            SizeMode::Logical => self.logical_size,
            SizeMode::Allocated => self.allocated_size,
        }
    }
}

/// Reason a path was skipped during least-privilege traversal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkipReason {
    PermissionDenied,
    VirtualFilesystem,
    CrossFilesystem,
    IoError,
}

/// Record of an entry skipped transparently during scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedEntry {
    pub path: PathBuf,
    pub reason: SkipReason,
    pub detail: String,
}

/// Aggregate scan telemetry (strictly local, never transmitted anywhere).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_logical_bytes: u64,
    pub total_allocated_bytes: u64,
    pub skipped_count: u64,
    pub permission_denied_count: u64,
    pub hardlink_dedup_count: u64,
    pub hardlink_saved_bytes: u64,
    pub duration_ms: u64,
    pub cancelled: bool,
}

/// Per-extension aggregated statistics.
#[derive(Debug, Clone)]
pub struct ExtensionStat {
    pub ext: String,
    pub category: FileCategory,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub file_count: u64,
}

/// Per-category aggregated statistics.
#[derive(Debug, Clone)]
pub struct CategoryStat {
    pub category: FileCategory,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub file_count: u64,
}

/// Age distribution bucket for stale-data discovery.
#[derive(Debug, Clone)]
pub struct AgeBucket {
    pub bucket_index: usize,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub file_count: u64,
}

/// Search / filter parameters for the tree and flat search view.
#[derive(Debug, Clone, Default)]
pub struct SearchFilter {
    pub query: String,
    pub min_size: Option<u64>,
    pub extension: Option<String>,
    pub category: Option<FileCategory>,
    pub files_only: bool,
    pub dirs_only: bool,
}

impl SearchFilter {
    pub fn is_active(&self) -> bool {
        !self.query.trim().is_empty()
            || self.min_size.is_some()
            || self.extension.is_some()
            || self.category.is_some()
            || self.files_only
            || self.dirs_only
    }
}

/// Column sorting criteria for the tree table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortColumn {
    Name,
    #[default]
    Size,
    Allocated,
    Percent,
    Files,
    Folders,
    Modified,
    Extension,
}

/// Arena-allocated filesystem tree produced by [`crate::core::scanner::scan_path`].
#[derive(Debug, Clone)]
pub struct ScanTree {
    pub root_path: PathBuf,
    pub nodes: Vec<Node>,
    pub extensions: ExtensionTable,
    pub skipped: Vec<SkippedEntry>,
    pub stats: ScanStats,
    pub scanned_at: i64,
}

impl ScanTree {
    #[inline]
    pub fn root(&self) -> NodeId {
        0
    }

    #[inline]
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id as usize]
    }

    /// Reconstruct the absolute filesystem path for any node.
    pub fn full_path(&self, id: NodeId) -> PathBuf {
        if id == 0 {
            return self.root_path.clone();
        }
        let mut parts: Vec<&str> = Vec::new();
        let mut cur = id;
        while cur != 0 {
            let n = &self.nodes[cur as usize];
            parts.push(&n.name);
            match n.parent {
                Some(p) => cur = p,
                None => break,
            }
        }
        let mut path = self.root_path.clone();
        for part in parts.into_iter().rev() {
            path.push(part);
        }
        path
    }

    /// Return ancestor chain from root (0) down to `id` inclusive.
    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        let mut chain = Vec::new();
        let mut cur = Some(id);
        while let Some(nid) = cur {
            chain.push(nid);
            cur = self.nodes[nid as usize].parent;
        }
        chain.reverse();
        chain
    }

    /// Return the largest files anywhere under `root`, sorted descending.
    pub fn top_files(&self, root: NodeId, mode: SizeMode, limit: usize) -> Vec<NodeId> {
        let mut files: Vec<NodeId> = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id as usize];
            if n.removed {
                continue;
            }
            if n.is_dir {
                for &c in &n.children {
                    stack.push(c);
                }
            } else {
                files.push(id);
            }
        }
        files.sort_unstable_by(|&a, &b| {
            self.nodes[b as usize]
                .size(mode)
                .cmp(&self.nodes[a as usize].size(mode))
        });
        files.truncate(limit);
        files
    }

    /// Aggregate file sizes and counts by extension under `root`.
    pub fn extension_breakdown(&self, root: NodeId, mode: SizeMode) -> Vec<ExtensionStat> {
        let ext_len = self.extensions.len();
        let mut logical = vec![0u64; ext_len];
        let mut allocated = vec![0u64; ext_len];
        let mut counts = vec![0u64; ext_len];

        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id as usize];
            if n.removed {
                continue;
            }
            if n.is_dir {
                for &c in &n.children {
                    stack.push(c);
                }
            } else {
                let idx = n.ext_id as usize;
                if idx < ext_len {
                    logical[idx] = logical[idx].saturating_add(n.logical_size);
                    allocated[idx] = allocated[idx].saturating_add(n.allocated_size);
                    counts[idx] += 1;
                }
            }
        }

        let mut result: Vec<ExtensionStat> = (0..ext_len)
            .filter(|&i| counts[i] > 0)
            .map(|i| {
                let raw = self.extensions.get(i as u16);
                let ext = if raw.is_empty() {
                    "(no ext)".to_string()
                } else {
                    format!(".{raw}")
                };
                ExtensionStat {
                    ext,
                    category: self.extensions.category(i as u16),
                    logical_size: logical[i],
                    allocated_size: allocated[i],
                    file_count: counts[i],
                }
            })
            .collect();

        result.sort_unstable_by(|a, b| match mode {
            SizeMode::Logical => b.logical_size.cmp(&a.logical_size),
            SizeMode::Allocated => b.allocated_size.cmp(&a.allocated_size),
        });
        result
    }

    /// Aggregate file sizes and counts by semantic category under `root`.
    pub fn category_breakdown(&self, root: NodeId, mode: SizeMode) -> Vec<CategoryStat> {
        let mut map: HashMap<FileCategory, (u64, u64, u64)> = HashMap::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id as usize];
            if n.removed {
                continue;
            }
            if n.is_dir {
                for &c in &n.children {
                    stack.push(c);
                }
            } else {
                let cat = self.extensions.category(n.ext_id);
                let entry = map.entry(cat).or_insert((0, 0, 0));
                entry.0 = entry.0.saturating_add(n.logical_size);
                entry.1 = entry.1.saturating_add(n.allocated_size);
                entry.2 += 1;
            }
        }

        let mut result: Vec<CategoryStat> = map
            .into_iter()
            .map(
                |(category, (logical_size, allocated_size, file_count))| CategoryStat {
                    category,
                    logical_size,
                    allocated_size,
                    file_count,
                },
            )
            .collect();

        result.sort_unstable_by(|a, b| match mode {
            SizeMode::Logical => b.logical_size.cmp(&a.logical_size),
            SizeMode::Allocated => b.allocated_size.cmp(&a.allocated_size),
        });
        result
    }

    /// Bucket files under `root` into 6 modification age intervals:
    /// 0: < 7d, 1: 7–30d, 2: 1–6m, 3: 6–12m, 4: 1–2y, 5: > 2y
    pub fn age_distribution(&self, root: NodeId, now_ts: i64) -> Vec<AgeBucket> {
        let mut buckets: Vec<AgeBucket> = (0..6)
            .map(|i| AgeBucket {
                bucket_index: i,
                logical_size: 0,
                allocated_size: 0,
                file_count: 0,
            })
            .collect();

        const DAY: i64 = 86_400;
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id as usize];
            if n.removed {
                continue;
            }
            if n.is_dir {
                for &c in &n.children {
                    stack.push(c);
                }
            } else {
                let age_secs = n.modified.map(|m| (now_ts - m).max(0)).unwrap_or(0);
                let idx = if age_secs < 7 * DAY {
                    0
                } else if age_secs < 30 * DAY {
                    1
                } else if age_secs < 180 * DAY {
                    2
                } else if age_secs < 365 * DAY {
                    3
                } else if age_secs < 730 * DAY {
                    4
                } else {
                    5
                };
                buckets[idx].logical_size =
                    buckets[idx].logical_size.saturating_add(n.logical_size);
                buckets[idx].allocated_size =
                    buckets[idx].allocated_size.saturating_add(n.allocated_size);
                buckets[idx].file_count += 1;
            }
        }
        buckets
    }

    /// Search for matching nodes under `root`.
    pub fn search(
        &self,
        root: NodeId,
        filter: &SearchFilter,
        mode: SizeMode,
        limit: usize,
    ) -> Vec<NodeId> {
        let q_lower = filter.query.trim().to_ascii_lowercase();
        let ext_lower = filter
            .extension
            .as_deref()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase());

        let mut matches = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let n = &self.nodes[id as usize];
            if n.removed {
                continue;
            }
            if id != root {
                let mut ok = true;
                if filter.files_only && n.is_dir {
                    ok = false;
                }
                if filter.dirs_only && !n.is_dir {
                    ok = false;
                }
                if ok
                    && let Some(min_s) = filter.min_size
                    && n.size(mode) < min_s
                {
                    ok = false;
                }
                if ok
                    && let Some(ref ext) = ext_lower
                    && (n.is_dir || self.extensions.get(n.ext_id) != ext.as_str())
                {
                    ok = false;
                }
                if ok
                    && let Some(cat) = filter.category
                    && (n.is_dir || self.extensions.category(n.ext_id) != cat)
                {
                    ok = false;
                }
                if ok && !q_lower.is_empty() && !n.name.to_ascii_lowercase().contains(&q_lower) {
                    ok = false;
                }
                if ok {
                    matches.push(id);
                }
            }
            if n.is_dir {
                for &c in &n.children {
                    stack.push(c);
                }
            }
        }

        matches.sort_unstable_by(|&a, &b| {
            self.nodes[b as usize]
                .size(mode)
                .cmp(&self.nodes[a as usize].size(mode))
        });
        matches.truncate(limit);
        matches
    }

    /// Mark a node (and its subtree) as removed and subtract its contribution from all ancestors.
    /// Allows instantaneous UI feedback after Move-to-Trash or Delete without a full rescan.
    pub fn mark_removed(&mut self, id: NodeId) {
        if id == 0 || self.nodes[id as usize].removed {
            return;
        }
        let logical = self.nodes[id as usize].logical_size;
        let allocated = self.nodes[id as usize].allocated_size;
        let files = if self.nodes[id as usize].is_dir {
            self.nodes[id as usize].file_count
        } else {
            1
        };
        let dirs = if self.nodes[id as usize].is_dir {
            self.nodes[id as usize].dir_count + 1
        } else {
            0
        };
        let parent = self.nodes[id as usize].parent;

        // Mark entire subtree removed
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            let n = &mut self.nodes[cur as usize];
            n.removed = true;
            for &c in &n.children {
                stack.push(c);
            }
        }

        // Remove from parent's children list
        if let Some(pid) = parent {
            self.nodes[pid as usize].children.retain(|&c| c != id);
        }

        // Subtract up the ancestor chain
        let mut cur = parent;
        while let Some(anc) = cur {
            let n = &mut self.nodes[anc as usize];
            n.logical_size = n.logical_size.saturating_sub(logical);
            n.allocated_size = n.allocated_size.saturating_sub(allocated);
            n.file_count = n.file_count.saturating_sub(files);
            n.dir_count = n.dir_count.saturating_sub(dirs);
            cur = n.parent;
        }

        self.stats.total_logical_bytes = self.stats.total_logical_bytes.saturating_sub(logical);
        self.stats.total_allocated_bytes =
            self.stats.total_allocated_bytes.saturating_sub(allocated);
        self.stats.total_files = self.stats.total_files.saturating_sub(files);
        self.stats.total_dirs = self.stats.total_dirs.saturating_sub(dirs);
    }

    /// Sort children of `dir_id` according to column and direction.
    pub fn sorted_children(
        &self,
        dir_id: NodeId,
        col: SortColumn,
        ascending: bool,
        mode: SizeMode,
    ) -> Vec<NodeId> {
        let mut kids: Vec<NodeId> = self.nodes[dir_id as usize]
            .children
            .iter()
            .copied()
            .filter(|&c| !self.nodes[c as usize].removed)
            .collect();

        kids.sort_unstable_by(|&a, &b| {
            let na = &self.nodes[a as usize];
            let nb = &self.nodes[b as usize];
            let ord = match col {
                SortColumn::Name => na
                    .name
                    .to_ascii_lowercase()
                    .cmp(&nb.name.to_ascii_lowercase()),
                SortColumn::Size | SortColumn::Percent => na.size(mode).cmp(&nb.size(mode)),
                SortColumn::Allocated => na.allocated_size.cmp(&nb.allocated_size),
                SortColumn::Files => na.file_count.cmp(&nb.file_count),
                SortColumn::Folders => na.dir_count.cmp(&nb.dir_count),
                SortColumn::Modified => na.modified.cmp(&nb.modified),
                SortColumn::Extension => self
                    .extensions
                    .get(na.ext_id)
                    .cmp(self.extensions.get(nb.ext_id)),
            };
            let final_ord = if ascending { ord } else { ord.reverse() };
            final_ord.then_with(|| na.name.cmp(&nb.name))
        });
        kids
    }
}
