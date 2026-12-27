use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, UNIX_EPOCH};

use chrono::Utc;
use rayon::prelude::*;

use crate::core::model::{
    ExtensionTable, Node, NodeId, ScanStats, ScanTree, SkipReason, SkippedEntry,
};

/// Configuration governing least-privilege filesystem traversal.
#[derive(Debug, Clone)]
pub struct ScanConfig {
    /// Stay on the same filesystem / mount device as the root path.
    pub same_filesystem: bool,
    /// Automatically skip Linux/Unix pseudo-filesystems (`/proc`, `/sys`, `/dev`).
    pub skip_virtual_fs: bool,
    /// Follow symbolic links (disabled by default to avoid loops & double counting).
    pub follow_symlinks: bool,
    /// Include hidden files and folders (dotfiles / Windows hidden).
    pub include_hidden: bool,
    /// Deduplicate hardlinked files by `(dev, ino)` so backups aren't double-counted.
    pub deduplicate_hardlinks: bool,
    /// Optional worker thread override (defaults to Rayon global pool).
    pub threads: Option<usize>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            same_filesystem: false,
            skip_virtual_fs: true,
            follow_symlinks: false,
            include_hidden: true,
            deduplicate_hardlinks: true,
            threads: None,
        }
    }
}

/// Real-time atomic progress handle shared between the scanner threads and the UI/CLI.
#[derive(Debug, Default)]
pub struct ScanProgress {
    pub files_scanned: AtomicU64,
    pub dirs_scanned: AtomicU64,
    pub bytes_scanned: AtomicU64,
    pub skipped_count: AtomicU64,
    pub permission_denied: AtomicU64,
    pub hardlink_dedup_count: AtomicU64,
    pub hardlink_saved_bytes: AtomicU64,
    pub cancel: AtomicBool,
    pub current_path: Mutex<String>,
}

impl ScanProgress {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn snapshot_current_path(&self) -> String {
        self.current_path
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

/// Intermediate recursive node built lock-free per thread before arena flattening.
struct TempNode {
    name: Box<str>,
    logical_size: u64,
    allocated_size: u64,
    file_count: u64,
    dir_count: u64,
    modified: Option<i64>,
    ext: Option<Box<str>>,
    is_dir: bool,
    is_symlink: bool,
    is_hidden: bool,
    is_hardlink_dup: bool,
    children: Vec<TempNode>,
}

struct WalkContext<'a> {
    config: &'a ScanConfig,
    progress: &'a ScanProgress,
    root_dev: Option<u64>,
    seen_inodes: Mutex<HashSet<(u64, u64)>>,
    skipped: Mutex<Vec<SkippedEntry>>,
}

impl<'a> WalkContext<'a> {
    fn record_skip(&self, path: PathBuf, reason: SkipReason, detail: String) {
        self.progress.skipped_count.fetch_add(1, Ordering::Relaxed);
        if reason == SkipReason::PermissionDenied {
            self.progress
                .permission_denied
                .fetch_add(1, Ordering::Relaxed);
        }
        if let Ok(mut guard) = self.skipped.lock() {
            // Keep up to 10,000 detailed skipped entries to bound memory on huge restricted trees.
            if guard.len() < 10_000 {
                guard.push(SkippedEntry {
                    path,
                    reason,
                    detail,
                });
            }
        }
    }
}

/// Scan a directory (or single file) in parallel and build a compact arena [`ScanTree`].
pub fn scan_path(
    root_path: &Path,
    config: &ScanConfig,
    progress: &Arc<ScanProgress>,
) -> Result<ScanTree, String> {
    let start = Instant::now();
    let canonical = clean_canonical_path(root_path);
    let root_meta = fs::symlink_metadata(&canonical)
        .map_err(|e| format!("Cannot access '{}': {e}", canonical.display()))?;

    let root_dev = get_device_id(&root_meta);

    let ctx = WalkContext {
        config,
        progress,
        root_dev,
        seen_inodes: Mutex::new(HashSet::new()),
        skipped: Mutex::new(Vec::new()),
    };

    let root_name = canonical
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| canonical.to_string_lossy().into_owned());

    let run_walk = || {
        if root_meta.is_dir() {
            walk_dir(&canonical, root_name.into_boxed_str(), &ctx, 0)
        } else {
            build_file_temp_node(&canonical, root_name.into_boxed_str(), &root_meta, &ctx)
        }
    };

    let temp_root = if let Some(n_threads) = config.threads {
        if let Ok(pool) = rayon::ThreadPoolBuilder::new()
            .num_threads(n_threads.max(1))
            .build()
        {
            pool.install(run_walk)
        } else {
            run_walk()
        }
    } else {
        run_walk()
    };

    // Flatten recursive TempNode into compact arena Vec<Node>
    let estimated = (progress.files_scanned.load(Ordering::Relaxed)
        + progress.dirs_scanned.load(Ordering::Relaxed)
        + 1)
    .min(5_000_000) as usize;
    let mut nodes: Vec<Node> = Vec::with_capacity(estimated);
    let mut extensions = ExtensionTable::new();
    flatten_node(temp_root, None, &mut nodes, &mut extensions);

    let skipped = ctx.skipped.into_inner().unwrap_or_default();

    let duration_ms = start.elapsed().as_millis() as u64;
    let root = &nodes[0];
    let stats = ScanStats {
        total_files: if root.is_dir { root.file_count } else { 1 },
        total_dirs: root.dir_count,
        total_logical_bytes: root.logical_size,
        total_allocated_bytes: root.allocated_size,
        skipped_count: progress.skipped_count.load(Ordering::Relaxed),
        permission_denied_count: progress.permission_denied.load(Ordering::Relaxed),
        hardlink_dedup_count: progress.hardlink_dedup_count.load(Ordering::Relaxed),
        hardlink_saved_bytes: progress.hardlink_saved_bytes.load(Ordering::Relaxed),
        duration_ms,
        cancelled: progress.is_cancelled(),
    };

    Ok(ScanTree {
        root_path: canonical,
        nodes,
        extensions,
        skipped,
        stats,
        scanned_at: Utc::now().timestamp(),
    })
}

fn walk_dir(path: &Path, name: Box<str>, ctx: &WalkContext<'_>, depth: usize) -> TempNode {
    ctx.progress.dirs_scanned.fetch_add(1, Ordering::Relaxed);
    if depth <= 3
        && let Ok(mut cur) = ctx.progress.current_path.try_lock()
    {
        *cur = path.to_string_lossy().into_owned();
    }

    if ctx.progress.is_cancelled() {
        return empty_dir_node(name, is_hidden_name(path));
    }

    let read_dir = match fs::read_dir(path) {
        Ok(rd) => rd,
        Err(e) => {
            let reason = if e.kind() == ErrorKind::PermissionDenied {
                SkipReason::PermissionDenied
            } else {
                SkipReason::IoError
            };
            ctx.record_skip(path.to_path_buf(), reason, e.to_string());
            return empty_dir_node(name, is_hidden_name(path));
        }
    };

    let mut subdirs: Vec<(PathBuf, Box<str>)> = Vec::new();
    let mut children: Vec<TempNode> = Vec::new();

    for entry_res in read_dir {
        if ctx.progress.is_cancelled() {
            break;
        }
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                let reason = if e.kind() == ErrorKind::PermissionDenied {
                    SkipReason::PermissionDenied
                } else {
                    SkipReason::IoError
                };
                ctx.record_skip(path.to_path_buf(), reason, e.to_string());
                continue;
            }
        };

        let child_path = entry.path();
        let child_name_os = entry.file_name();
        let child_name_str = child_name_os.to_string_lossy();
        let hidden = is_hidden_entry(&child_name_str, &child_path);

        if !ctx.config.include_hidden && hidden {
            continue;
        }

        if ctx.config.skip_virtual_fs && is_virtual_fs_path(&child_path) {
            ctx.record_skip(
                child_path,
                SkipReason::VirtualFilesystem,
                "Virtual kernel pseudo-filesystem".to_string(),
            );
            continue;
        }

        let meta_res = if ctx.config.follow_symlinks {
            fs::metadata(&child_path)
        } else {
            fs::symlink_metadata(&child_path)
        };

        let meta = match meta_res {
            Ok(m) => m,
            Err(e) => {
                let reason = if e.kind() == ErrorKind::PermissionDenied {
                    SkipReason::PermissionDenied
                } else {
                    SkipReason::IoError
                };
                ctx.record_skip(child_path, reason, e.to_string());
                continue;
            }
        };

        if ctx.config.same_filesystem
            && let (Some(rdev), Some(cdev)) = (ctx.root_dev, get_device_id(&meta))
            && rdev != cdev
        {
            ctx.record_skip(
                child_path,
                SkipReason::CrossFilesystem,
                "Different mounted filesystem".to_string(),
            );
            continue;
        }

        let ft = meta.file_type();
        let is_symlink = ft.is_symlink();
        let boxed_name = child_name_str.into_owned().into_boxed_str();

        if ft.is_dir() && (!is_symlink || ctx.config.follow_symlinks) {
            subdirs.push((child_path, boxed_name));
        } else {
            children.push(build_file_temp_node(&child_path, boxed_name, &meta, ctx));
        }
    }

    // Fan out subdirectory traversal in parallel via Rayon work-stealing
    let dir_nodes: Vec<TempNode> = if subdirs.len() > 1 && depth < 16 {
        subdirs
            .into_par_iter()
            .map(|(p, n)| walk_dir(&p, n, ctx, depth + 1))
            .collect()
    } else {
        subdirs
            .into_iter()
            .map(|(p, n)| walk_dir(&p, n, ctx, depth + 1))
            .collect()
    };

    children.extend(dir_nodes);

    // Aggregate metrics bottom-up
    let mut logical_size = 0u64;
    let mut allocated_size = 0u64;
    let mut file_count = 0u64;
    let mut dir_count = 0u64;
    let mut latest_mod = fs::symlink_metadata(path)
        .ok()
        .and_then(|m| modified_unix(&m));

    for c in &children {
        logical_size = logical_size.saturating_add(c.logical_size);
        allocated_size = allocated_size.saturating_add(c.allocated_size);
        if c.is_dir {
            file_count += c.file_count;
            dir_count += c.dir_count + 1;
        } else {
            file_count += 1;
        }
        if let Some(cm) = c.modified {
            latest_mod = Some(latest_mod.map_or(cm, |lm| lm.max(cm)));
        }
    }

    // Default sort descending by logical size
    children.sort_unstable_by(|a, b| {
        b.logical_size
            .cmp(&a.logical_size)
            .then_with(|| a.name.cmp(&b.name))
    });

    TempNode {
        name,
        logical_size,
        allocated_size,
        file_count,
        dir_count,
        modified: latest_mod,
        ext: None,
        is_dir: true,
        is_symlink: false,
        is_hidden: is_hidden_name(path),
        is_hardlink_dup: false,
        children,
    }
}

fn build_file_temp_node(
    path: &Path,
    name: Box<str>,
    meta: &fs::Metadata,
    ctx: &WalkContext<'_>,
) -> TempNode {
    let is_symlink = meta.file_type().is_symlink();
    let raw_logical = if is_symlink { 0 } else { meta.len() };
    let raw_allocated = if is_symlink {
        0
    } else {
        get_allocated_size(path, meta)
    };

    let mut is_hardlink_dup = false;
    if ctx.config.deduplicate_hardlinks
        && !is_symlink
        && let Some(key) = hardlink_key(meta)
        && let Ok(mut guard) = ctx.seen_inodes.lock()
        && !guard.insert(key)
    {
        is_hardlink_dup = true;
        ctx.progress
            .hardlink_dedup_count
            .fetch_add(1, Ordering::Relaxed);
        ctx.progress
            .hardlink_saved_bytes
            .fetch_add(raw_allocated, Ordering::Relaxed);
    }

    let logical_size = if is_hardlink_dup { 0 } else { raw_logical };
    let allocated_size = if is_hardlink_dup { 0 } else { raw_allocated };

    ctx.progress.files_scanned.fetch_add(1, Ordering::Relaxed);
    ctx.progress
        .bytes_scanned
        .fetch_add(logical_size, Ordering::Relaxed);

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 24)
        .map(|e| e.to_ascii_lowercase().into_boxed_str());

    TempNode {
        name,
        logical_size,
        allocated_size,
        file_count: 1,
        dir_count: 0,
        modified: modified_unix(meta),
        ext,
        is_dir: false,
        is_symlink,
        is_hidden: is_hidden_name(path),
        is_hardlink_dup,
        children: Vec::new(),
    }
}

fn empty_dir_node(name: Box<str>, is_hidden: bool) -> TempNode {
    TempNode {
        name,
        logical_size: 0,
        allocated_size: 0,
        file_count: 0,
        dir_count: 0,
        modified: None,
        ext: None,
        is_dir: true,
        is_symlink: false,
        is_hidden,
        is_hardlink_dup: false,
        children: Vec::new(),
    }
}

fn flatten_node(
    temp: TempNode,
    parent: Option<NodeId>,
    nodes: &mut Vec<Node>,
    extensions: &mut ExtensionTable,
) -> NodeId {
    let id = nodes.len() as NodeId;
    let ext_id = temp
        .ext
        .as_deref()
        .map(|e| extensions.intern(e))
        .unwrap_or(0);

    nodes.push(Node {
        name: temp.name,
        parent,
        children: Vec::with_capacity(temp.children.len()),
        logical_size: temp.logical_size,
        allocated_size: temp.allocated_size,
        file_count: temp.file_count,
        dir_count: temp.dir_count,
        modified: temp.modified,
        ext_id,
        is_dir: temp.is_dir,
        is_symlink: temp.is_symlink,
        is_hidden: temp.is_hidden,
        is_hardlink_dup: temp.is_hardlink_dup,
        removed: false,
    });

    let mut child_ids = Vec::with_capacity(temp.children.len());
    for child in temp.children {
        let cid = flatten_node(child, Some(id), nodes, extensions);
        child_ids.push(cid);
    }
    nodes[id as usize].children = child_ids;
    id
}

fn modified_unix(meta: &fs::Metadata) -> Option<i64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

fn is_hidden_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|s| s.starts_with('.') && s != "." && s != "..")
}

fn is_hidden_entry(name: &str, _path: &Path) -> bool {
    name.starts_with('.') && name != "." && name != ".."
}

#[cfg(target_os = "linux")]
fn is_virtual_fs_path(path: &Path) -> bool {
    matches!(path.to_str(), Some("/proc" | "/sys" | "/dev" | "/run/udev"))
}

#[cfg(not(target_os = "linux"))]
fn is_virtual_fs_path(_path: &Path) -> bool {
    false
}

#[cfg(unix)]
fn get_device_id(meta: &fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.dev())
}

#[cfg(not(unix))]
fn get_device_id(_meta: &fs::Metadata) -> Option<u64> {
    None
}

#[cfg(unix)]
fn hardlink_key(meta: &fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    if meta.nlink() > 1 {
        Some((meta.dev(), meta.ino()))
    } else {
        None
    }
}

#[cfg(not(unix))]
fn hardlink_key(_meta: &fs::Metadata) -> Option<(u64, u64)> {
    None
}

#[cfg(unix)]
fn get_allocated_size(_path: &Path, meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.blocks().saturating_mul(512)
}

#[cfg(windows)]
fn get_allocated_size(path: &Path, meta: &fs::Metadata) -> u64 {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE};

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut high: u32 = 0;
    #[allow(unsafe_code)]
    let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
    if low != INVALID_FILE_SIZE || high != 0 {
        ((high as u64) << 32) | (low as u64)
    } else {
        // Fallback: round up to 4 KiB NTFS cluster
        let len = meta.len();
        if len == 0 {
            0
        } else {
            len.div_ceil(4096) * 4096
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn get_allocated_size(_path: &Path, meta: &fs::Metadata) -> u64 {
    meta.len()
}

/// Canonicalize a path and strip Windows verbatim `\\?\` prefixes for clean display & Explorer interop.
fn clean_canonical_path(path: &Path) -> PathBuf {
    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        let s = canon.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    canon
}
