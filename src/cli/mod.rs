use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::core::duplicates::{DupProgress, find_duplicates};
use crate::core::export::{
    diff_snapshots, export_csv, export_html, export_json, export_markdown, load_snapshot,
};
use crate::core::format::{
    SizeMode, SizeUnit, format_bytes, format_count, format_duration_ms, format_percent,
    format_timestamp, parse_size_filter,
};
use crate::core::scanner::{ScanConfig, ScanProgress, scan_path};

pub struct CliScanArgs {
    pub path: PathBuf,
    pub depth: usize,
    pub top: usize,
    pub decimal: bool,
    pub allocated: bool,
    pub same_fs: bool,
    pub no_skip_virtual: bool,
    pub follow_symlinks: bool,
    pub no_hidden: bool,
    pub duplicates: Option<String>,
    pub export_json: Option<PathBuf>,
    pub export_csv: Option<PathBuf>,
    pub export_html: Option<PathBuf>,
    pub export_md: Option<PathBuf>,
    pub threads: Option<usize>,
}

pub fn run_cli_scan(args: CliScanArgs) -> Result<(), String> {
    let unit = if args.decimal {
        SizeUnit::Decimal
    } else {
        SizeUnit::Binary
    };
    let mode = if args.allocated {
        SizeMode::Allocated
    } else {
        SizeMode::Logical
    };

    let config = ScanConfig {
        same_filesystem: args.same_fs,
        skip_virtual_fs: !args.no_skip_virtual,
        follow_symlinks: args.follow_symlinks,
        include_hidden: !args.no_hidden,
        deduplicate_hardlinks: true,
        threads: args.threads,
    };

    let progress = ScanProgress::new();
    let p_monitor = progress.clone();
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done_bg = done.clone();

    let reporter = std::thread::spawn(move || {
        while !done_bg.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(120));
            if done_bg.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let f = p_monitor
                .files_scanned
                .load(std::sync::atomic::Ordering::Relaxed);
            let b = p_monitor
                .bytes_scanned
                .load(std::sync::atomic::Ordering::Relaxed);
            eprint!(
                "\rScanning... {} files | {}    ",
                format_count(f),
                format_bytes(b, unit)
            );
        }
    });

    let tree = scan_path(&args.path, &config, &progress)?;
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = reporter.join();
    eprintln!("\r                                                        \r");

    let root = tree.root();
    let rn = tree.node(root);
    let total = rn.size(mode).max(1);

    println!(
        "TreeLens v{} — Disk Usage Report",
        env!("CARGO_PKG_VERSION")
    );
    println!("Path:      {}", tree.root_path.display());
    println!(
        "Logical:   {}  |  Allocated: {}",
        format_bytes(rn.logical_size, unit),
        format_bytes(rn.allocated_size, unit)
    );
    println!(
        "Items:     {} files, {} folders  |  Time: {}  |  Skipped: {} ({} restricted)",
        format_count(tree.stats.total_files),
        format_count(tree.stats.total_dirs),
        format_duration_ms(tree.stats.duration_ms),
        format_count(tree.stats.skipped_count),
        format_count(tree.stats.permission_denied_count),
    );
    println!("{}", "─".repeat(78));

    print_tree_cli(&tree, root, 0, args.depth, total, unit, mode, "");

    if args.top > 0 {
        println!("\nTop {} Largest Files:", args.top);
        println!("{}", "─".repeat(78));
        for (idx, fid) in tree.top_files(root, mode, args.top).into_iter().enumerate() {
            let f = tree.node(fid);
            println!(
                "{:>3}. {:>11}  {:>16}  {}",
                idx + 1,
                format_bytes(f.size(mode), unit),
                format_timestamp(f.modified),
                tree.full_path(fid).display()
            );
        }
    }

    if let Some(ref min_str) = args.duplicates {
        let min_bytes = parse_size_filter(min_str).unwrap_or(1_048_576);
        let dp = DupProgress::new();
        let report = find_duplicates(&tree, root, min_bytes, &dp);
        println!(
            "\nExact Duplicates (BLAKE3, min {}): {} groups, {} reclaimable",
            format_bytes(min_bytes, unit),
            report.groups.len(),
            format_bytes(report.total_reclaimable_bytes, unit)
        );
        println!("{}", "─".repeat(78));
        for (i, g) in report.groups.iter().take(25).enumerate() {
            println!(
                "Group #{}: {} x {} ({} reclaimable) [{}]",
                i + 1,
                g.files.len(),
                format_bytes(g.file_size, unit),
                format_bytes(g.reclaimable_bytes, unit),
                &g.hash[..12]
            );
            for (_, p) in &g.files {
                println!("   • {}", p.display());
            }
        }
    }

    if let Some(ref dest) = args.export_json {
        export_json(&tree, root, dest)?;
        println!("Exported JSON snapshot -> {}", dest.display());
    }
    if let Some(ref dest) = args.export_csv {
        export_csv(&tree, root, dest)?;
        println!("Exported CSV table -> {}", dest.display());
    }
    if let Some(ref dest) = args.export_html {
        export_html(&tree, root, unit, mode, dest)?;
        println!("Exported HTML report -> {}", dest.display());
    }
    if let Some(ref dest) = args.export_md {
        export_markdown(&tree, root, unit, mode, dest)?;
        println!("Exported Markdown summary -> {}", dest.display());
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn print_tree_cli(
    tree: &crate::core::model::ScanTree,
    id: crate::core::model::NodeId,
    depth: usize,
    max_depth: usize,
    root_total: u64,
    unit: SizeUnit,
    mode: SizeMode,
    prefix: &str,
) {
    let n = tree.node(id);
    if depth >= max_depth {
        return;
    }
    let children: Vec<_> = n
        .children
        .iter()
        .copied()
        .filter(|&c| !tree.node(c).removed)
        .take(25)
        .collect();
    let count = children.len();
    for (i, cid) in children.into_iter().enumerate() {
        let c = tree.node(cid);
        let is_last = i + 1 == count;
        let branch = if is_last { "└── " } else { "├── " };
        let pct = (c.size(mode) as f64 / root_total as f64).clamp(0.0, 1.0);
        let filled = (pct * 16.0).round() as usize;
        let bar: String = "█".repeat(filled) + &"░".repeat(16 - filled);
        let kind = if c.is_dir { "/" } else { "" };
        println!(
            "{:>10} {:>6} [{}] {}{}{}{}",
            format_bytes(c.size(mode), unit),
            format_percent(c.size(mode), root_total),
            bar,
            prefix,
            branch,
            c.name,
            kind
        );
        if c.is_dir && depth + 1 < max_depth {
            let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
            print_tree_cli(
                tree,
                cid,
                depth + 1,
                max_depth,
                root_total,
                unit,
                mode,
                &next_prefix,
            );
        }
    }
}

pub fn run_cli_diff(old_path: &Path, new_path: &Path, decimal: bool) -> Result<(), String> {
    let unit = if decimal {
        SizeUnit::Decimal
    } else {
        SizeUnit::Binary
    };
    let old = load_snapshot(old_path)?;
    let new = load_snapshot(new_path)?;
    let diff = diff_snapshots(&old, &new);

    println!("TreeLens Snapshot Diff");
    println!(
        "Old: {} ({})",
        diff.old_root,
        format_bytes(diff.old_total, unit)
    );
    println!(
        "New: {} ({})",
        diff.new_root,
        format_bytes(diff.new_total, unit)
    );
    let sign = if diff.net_delta >= 0 { "+" } else { "-" };
    println!(
        "Net Change: {}{}",
        sign,
        format_bytes(diff.net_delta.unsigned_abs() as u64, unit)
    );
    println!("{}", "─".repeat(78));
    for item in diff.items.iter().take(40) {
        let s = if item.delta >= 0 { "+" } else { "-" };
        let kind = if item.is_dir { "[DIR]" } else { "     " };
        println!(
            "{}{:>10}  {}  {}",
            s,
            format_bytes(item.delta.unsigned_abs() as u64, unit),
            kind,
            item.path
        );
    }
    Ok(())
}
