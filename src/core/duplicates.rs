use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rayon::prelude::*;

use crate::core::model::{NodeId, ScanTree};

/// A set of byte-for-byte identical files confirmed via BLAKE3 cryptographic hashing.
#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub file_size: u64,
    pub hash: String,
    pub files: Vec<(NodeId, PathBuf)>,
    pub reclaimable_bytes: u64,
}

/// Complete duplicate detection report.
#[derive(Debug, Clone, Default)]
pub struct DuplicateReport {
    pub groups: Vec<DuplicateGroup>,
    pub total_duplicate_files: u64,
    pub total_reclaimable_bytes: u64,
    pub files_hashed: u64,
    pub duration_ms: u64,
    pub cancelled: bool,
}

#[derive(Debug, Default)]
pub struct DupProgress {
    pub candidates: AtomicU64,
    pub hashed: AtomicU64,
    pub cancel: AtomicBool,
}

impl DupProgress {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
}

/// Fast 3-stage exact duplicate detector:
/// 1. Group files >= `min_size` by exact logical byte size.
/// 2. Compute partial BLAKE3 hash (first 8 KiB + last 8 KiB) in parallel.
/// 3. Compute full streaming BLAKE3 hash only for partial-hash collisions.
pub fn find_duplicates(
    tree: &ScanTree,
    root: NodeId,
    min_size: u64,
    progress: &Arc<DupProgress>,
) -> DuplicateReport {
    let start = std::time::Instant::now();

    // Stage 1: Group by exact size
    let mut by_size: HashMap<u64, Vec<(NodeId, PathBuf)>> = HashMap::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let n = tree.node(id);
        if n.removed || n.is_symlink || n.is_hardlink_dup {
            continue;
        }
        if n.is_dir {
            for &c in &n.children {
                stack.push(c);
            }
        } else if n.logical_size >= min_size {
            by_size
                .entry(n.logical_size)
                .or_default()
                .push((id, tree.full_path(id)));
        }
    }

    let size_candidates: Vec<(u64, Vec<(NodeId, PathBuf)>)> = by_size
        .into_iter()
        .filter(|(_, list)| list.len() >= 2)
        .collect();

    let total_candidates: u64 = size_candidates.iter().map(|(_, v)| v.len() as u64).sum();
    progress
        .candidates
        .store(total_candidates, Ordering::Relaxed);

    // Stage 2: Partial hash (head + tail 8 KiB)
    let partial_groups: Vec<(u64, Vec<(NodeId, PathBuf)>)> = size_candidates
        .into_par_iter()
        .flat_map(|(size, files)| {
            if progress.cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            let mut by_partial: HashMap<[u8; 32], Vec<(NodeId, PathBuf)>> = HashMap::new();
            for (nid, path) in files {
                if progress.cancel.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(h) = partial_blake3(&path, size) {
                    by_partial.entry(h).or_default().push((nid, path));
                }
            }
            by_partial
                .into_values()
                .filter(|v| v.len() >= 2)
                .map(|v| (size, v))
                .collect::<Vec<_>>()
        })
        .collect();

    // Stage 3: Full cryptographic BLAKE3 hash
    let mut groups: Vec<DuplicateGroup> = partial_groups
        .into_par_iter()
        .flat_map(|(size, files)| {
            if progress.cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            let mut by_full: HashMap<String, Vec<(NodeId, PathBuf)>> = HashMap::new();
            for (nid, path) in files {
                if progress.cancel.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(hex) = full_blake3(&path) {
                    progress.hashed.fetch_add(1, Ordering::Relaxed);
                    by_full.entry(hex).or_default().push((nid, path));
                }
            }
            by_full
                .into_iter()
                .filter(|(_, v)| v.len() >= 2)
                .map(|(hash, mut v)| {
                    v.sort_by(|a, b| a.1.cmp(&b.1));
                    let reclaimable_bytes = size.saturating_mul((v.len() - 1) as u64);
                    DuplicateGroup {
                        file_size: size,
                        hash,
                        files: v,
                        reclaimable_bytes,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();

    groups.sort_unstable_by_key(|a| std::cmp::Reverse(a.reclaimable_bytes));

    let total_duplicate_files: u64 = groups.iter().map(|g| (g.files.len() - 1) as u64).sum();
    let total_reclaimable_bytes: u64 = groups.iter().map(|g| g.reclaimable_bytes).sum();

    DuplicateReport {
        groups,
        total_duplicate_files,
        total_reclaimable_bytes,
        files_hashed: progress.hashed.load(Ordering::Relaxed),
        duration_ms: start.elapsed().as_millis() as u64,
        cancelled: progress.cancel.load(Ordering::Relaxed),
    }
}

fn partial_blake3(path: &Path, file_size: u64) -> std::io::Result<[u8; 32]> {
    const CHUNK: usize = 8192;
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; CHUNK];

    let n = file.read(&mut buf)?;
    hasher.update(&buf[..n]);

    if file_size > CHUNK as u64 {
        let tail_start = file_size.saturating_sub(CHUNK as u64);
        file.seek(SeekFrom::Start(tail_start))?;
        let m = file.read(&mut buf)?;
        hasher.update(&buf[..m]);
    }

    Ok(*hasher.finalize().as_bytes())
}

fn full_blake3(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}
