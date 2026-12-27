use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::format::{
    SizeMode, SizeUnit, format_bytes, format_count, format_percent, format_timestamp,
};
use crate::core::model::{NodeId, ScanStats, ScanTree};

/// Portable JSON snapshot schema for exporting & comparing disk usage over time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub format_version: u32,
    pub tool: String,
    pub root_path: String,
    pub scanned_at: i64,
    pub stats: ScanStats,
    pub entries: Vec<SnapshotEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub path: String,
    pub is_dir: bool,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub modified: Option<i64>,
    pub extension: String,
}

/// Difference between two snapshots for growth/shrink tracking.
#[derive(Debug, Clone)]
pub struct SnapshotDiffItem {
    pub path: String,
    pub is_dir: bool,
    pub old_size: u64,
    pub new_size: u64,
    pub delta: i128,
}

#[derive(Debug, Clone)]
pub struct SnapshotDiff {
    pub old_root: String,
    pub new_root: String,
    pub old_total: u64,
    pub new_total: u64,
    pub net_delta: i128,
    pub items: Vec<SnapshotDiffItem>,
}

/// Build a serializable [`Snapshot`] from a [`ScanTree`] up to `max_depth` (None = full tree).
pub fn build_snapshot(tree: &ScanTree, root: NodeId, max_depth: Option<usize>) -> Snapshot {
    let mut entries = Vec::new();
    collect_entries(tree, root, 0, max_depth, &mut entries);
    Snapshot {
        format_version: 1,
        tool: format!("TreeLens {}", env!("CARGO_PKG_VERSION")),
        root_path: tree.full_path(root).to_string_lossy().into_owned(),
        scanned_at: tree.scanned_at,
        stats: tree.stats.clone(),
        entries,
    }
}

fn collect_entries(
    tree: &ScanTree,
    id: NodeId,
    depth: usize,
    max_depth: Option<usize>,
    out: &mut Vec<SnapshotEntry>,
) {
    let n = tree.node(id);
    if n.removed {
        return;
    }
    out.push(SnapshotEntry {
        path: tree.full_path(id).to_string_lossy().into_owned(),
        is_dir: n.is_dir,
        logical_size: n.logical_size,
        allocated_size: n.allocated_size,
        file_count: n.file_count,
        dir_count: n.dir_count,
        modified: n.modified,
        extension: tree.extensions.get(n.ext_id).to_string(),
    });
    if let Some(md) = max_depth
        && depth >= md
    {
        return;
    }
    for &c in &n.children {
        collect_entries(tree, c, depth + 1, max_depth, out);
    }
}

/// Export scan tree as pretty JSON snapshot.
pub fn export_json(tree: &ScanTree, root: NodeId, dest: &Path) -> Result<(), String> {
    let snap = build_snapshot(tree, root, None);
    let data = serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())?;
    fs::write(dest, data).map_err(|e| e.to_string())
}

/// Load a saved JSON snapshot from disk.
pub fn load_snapshot(path: &Path) -> Result<Snapshot, String> {
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&data).map_err(|e| e.to_string())
}

/// Compute growth/shrink diff between two snapshots.
pub fn diff_snapshots(old: &Snapshot, new: &Snapshot) -> SnapshotDiff {
    let old_map: HashMap<&str, &SnapshotEntry> =
        old.entries.iter().map(|e| (e.path.as_str(), e)).collect();
    let new_map: HashMap<&str, &SnapshotEntry> =
        new.entries.iter().map(|e| (e.path.as_str(), e)).collect();

    let mut items = Vec::new();
    for (path, ne) in &new_map {
        let old_size = old_map.get(path).map(|e| e.logical_size).unwrap_or(0);
        let delta = ne.logical_size as i128 - old_size as i128;
        if delta != 0 {
            items.push(SnapshotDiffItem {
                path: (*path).to_string(),
                is_dir: ne.is_dir,
                old_size,
                new_size: ne.logical_size,
                delta,
            });
        }
    }
    for (path, oe) in &old_map {
        if !new_map.contains_key(path) && oe.logical_size > 0 {
            items.push(SnapshotDiffItem {
                path: (*path).to_string(),
                is_dir: oe.is_dir,
                old_size: oe.logical_size,
                new_size: 0,
                delta: -(oe.logical_size as i128),
            });
        }
    }

    items.sort_unstable_by_key(|a| std::cmp::Reverse(a.delta.abs()));

    let old_total = old.stats.total_logical_bytes;
    let new_total = new.stats.total_logical_bytes;
    SnapshotDiff {
        old_root: old.root_path.clone(),
        new_root: new.root_path.clone(),
        old_total,
        new_total,
        net_delta: new_total as i128 - old_total as i128,
        items,
    }
}

/// Export scan results as RFC 4180 CSV.
pub fn export_csv(tree: &ScanTree, root: NodeId, dest: &Path) -> Result<(), String> {
    let mut out = String::from(
        "Path,Type,LogicalBytes,AllocatedBytes,Files,Folders,Extension,LastModified\n",
    );
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        let n = tree.node(id);
        if n.removed {
            continue;
        }
        let path = tree.full_path(id).to_string_lossy().into_owned();
        let escaped = path.replace('"', "\"\"");
        let kind = if n.is_dir { "Directory" } else { "File" };
        let ext = tree.extensions.get(n.ext_id);
        let mtime = format_timestamp(n.modified);
        out.push_str(&format!(
            "\"{escaped}\",{kind},{},{},{},{},\"{ext}\",\"{mtime}\"\n",
            n.logical_size, n.allocated_size, n.file_count, n.dir_count
        ));
        for &c in n.children.iter().rev() {
            stack.push(c);
        }
    }
    fs::write(dest, out).map_err(|e| e.to_string())
}

/// Export a concise Markdown report.
pub fn export_markdown(
    tree: &ScanTree,
    root: NodeId,
    unit: SizeUnit,
    mode: SizeMode,
    dest: &Path,
) -> Result<(), String> {
    let rn = tree.node(root);
    let total = rn.size(mode).max(1);
    let mut md = format!(
        "# TreeLens Disk Usage Report\n\n- **Path:** `{}`\n- **Logical Size:** {}\n- **Allocated Size:** {}\n- **Files:** {} | **Folders:** {}\n- **Skipped / Restricted:** {}\n\n## Largest Direct Children\n\n| Name | Type | Size | Allocated | Share | Files |\n| :--- | :--- | ---: | ---: | ---: | ---: |\n",
        tree.full_path(root).display(),
        format_bytes(rn.logical_size, unit),
        format_bytes(rn.allocated_size, unit),
        format_count(rn.file_count),
        format_count(rn.dir_count),
        format_count(tree.stats.skipped_count),
    );

    for &cid in rn.children.iter().take(50) {
        let c = tree.node(cid);
        if c.removed {
            continue;
        }
        let kind = if c.is_dir { "Folder" } else { "File" };
        md.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} |\n",
            c.name,
            kind,
            format_bytes(c.logical_size, unit),
            format_bytes(c.allocated_size, unit),
            format_percent(c.size(mode), total),
            format_count(c.file_count),
        ));
    }

    md.push_str(
        "\n## Top 25 Largest Files\n\n| File | Size | Modified |\n| :--- | ---: | :--- |\n",
    );
    for fid in tree.top_files(root, mode, 25) {
        let f = tree.node(fid);
        md.push_str(&format!(
            "| `{}` | {} | {} |\n",
            tree.full_path(fid).display(),
            format_bytes(f.size(mode), unit),
            format_timestamp(f.modified),
        ));
    }

    fs::write(dest, md).map_err(|e| e.to_string())
}

/// Export a standalone, offline, zero-dependency interactive HTML report.
pub fn export_html(
    tree: &ScanTree,
    root: NodeId,
    unit: SizeUnit,
    mode: SizeMode,
    dest: &Path,
) -> Result<(), String> {
    let rn = tree.node(root);
    let total = rn.size(mode).max(1);
    let root_str = escape_html(&tree.full_path(root).to_string_lossy());

    let mut rows = String::new();
    for &cid in rn.children.iter().take(200) {
        let c = tree.node(cid);
        if c.removed {
            continue;
        }
        let pct = (c.size(mode) as f64 / total as f64) * 100.0;
        let icon = if c.is_dir { "📁" } else { "📄" };
        rows.push_str(&format!(
            "<tr><td>{icon} {}</td><td>{}</td><td>{}</td><td><div class='bar'><div class='fill' style='width:{:.1}%'></div><span>{}</span></div></td><td>{}</td><td>{}</td></tr>\n",
            escape_html(&c.name),
            format_bytes(c.logical_size, unit),
            format_bytes(c.allocated_size, unit),
            pct.min(100.0),
            format_percent(c.size(mode), total),
            format_count(c.file_count),
            format_timestamp(c.modified),
        ));
    }

    let mut top_rows = String::new();
    for fid in tree.top_files(root, mode, 50) {
        let f = tree.node(fid);
        top_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            escape_html(&tree.full_path(fid).to_string_lossy()),
            format_bytes(f.size(mode), unit),
            format_timestamp(f.modified),
        ));
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>TreeLens Report — {root_str}</title>
<style>
  :root {{ --bg:#0f1419; --card:#161d26; --border:#25303f; --text:#e6edf3; --muted:#8b949e; --accent:#10b981; --accent2:#06b6d4; }}
  body {{ margin:0; font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--text); padding:28px; }}
  .wrap {{ max-width:1200px; margin:0 auto; }}
  h1 {{ margin:0 0 8px; font-size:1.6rem; color:var(--accent); }}
  .sub {{ color:var(--muted); margin-bottom:20px; word-break:break-all; }}
  .cards {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(200px,1fr)); gap:14px; margin-bottom:24px; }}
  .card {{ background:var(--card); border:1px solid var(--border); border-radius:10px; padding:16px; }}
  .card .lbl {{ color:var(--muted); font-size:0.8rem; text-transform:uppercase; }}
  .card .val {{ font-size:1.35rem; font-weight:700; margin-top:4px; }}
  table {{ width:100%; border-collapse:collapse; background:var(--card); border:1px solid var(--border); border-radius:10px; overflow:hidden; margin-bottom:28px; }}
  th, td {{ text-align:left; padding:10px 12px; border-bottom:1px solid var(--border); font-size:0.9rem; }}
  th {{ background:#1b2430; color:var(--muted); font-weight:600; }}
  .bar {{ position:relative; background:#0b0f14; border-radius:6px; height:20px; min-width:120px; overflow:hidden; }}
  .fill {{ position:absolute; top:0; left:0; bottom:0; background:linear-gradient(90deg,var(--accent),var(--accent2)); opacity:0.65; }}
  .bar span {{ position:relative; z-index:1; padding-left:8px; font-size:0.8rem; line-height:20px; }}
  input {{ width:100%; max-width:380px; padding:9px 12px; margin-bottom:12px; border-radius:8px; border:1px solid var(--border); background:var(--card); color:var(--text); }}
  footer {{ color:var(--muted); font-size:0.8rem; text-align:center; margin-top:20px; }}
</style>
</head>
<body>
<div class="wrap">
  <h1>TreeLens Disk Usage Report</h1>
  <div class="sub">{root_str}</div>
  <div class="cards">
    <div class="card"><div class="lbl">Logical Size</div><div class="val">{}</div></div>
    <div class="card"><div class="lbl">Allocated Size</div><div class="val">{}</div></div>
    <div class="card"><div class="lbl">Files / Folders</div><div class="val">{} / {}</div></div>
    <div class="card"><div class="lbl">Skipped / Restricted</div><div class="val">{}</div></div>
  </div>
  <h2>Largest Children</h2>
  <input type="search" id="q" placeholder="Filter table..." oninput="filterTable()">
  <table id="t"><thead><tr><th>Name</th><th>Logical</th><th>Allocated</th><th>Share</th><th>Files</th><th>Modified</th></tr></thead><tbody>{rows}</tbody></table>
  <h2>Top 50 Largest Files</h2>
  <table><thead><tr><th>Path</th><th>Size</th><th>Modified</th></tr></thead><tbody>{top_rows}</tbody></table>
  <footer>Generated locally offline by TreeLens (GPL-3.0) — Zero telemetry.</footer>
</div>
<script>
function filterTable() {{
  const q = document.getElementById('q').value.toLowerCase();
  for (const tr of document.querySelectorAll('#t tbody tr')) {{
    tr.style.display = tr.textContent.toLowerCase().includes(q) ? '' : 'none';
  }}
}}
</script>
</body>
</html>"#,
        format_bytes(rn.logical_size, unit),
        format_bytes(rn.allocated_size, unit),
        format_count(rn.file_count),
        format_count(rn.dir_count),
        format_count(tree.stats.skipped_count),
    );

    fs::write(dest, html).map_err(|e| e.to_string())
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
