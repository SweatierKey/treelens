use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use tempfile::TempDir;

use treelens::core::duplicates::{DupProgress, find_duplicates};
use treelens::core::export::{
    diff_snapshots, export_csv, export_html, export_json, export_markdown, load_snapshot,
};
use treelens::core::format::{
    SizeMode, SizeUnit, format_bytes, format_count, format_percent, parse_size_filter,
};
use treelens::core::model::{FileCategory, SearchFilter};
use treelens::core::scanner::{ScanConfig, ScanProgress, scan_path};
use treelens::i18n::Language;

fn write_sized(path: &Path, size: usize, byte: u8) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    let mut f = File::create(path).unwrap();
    f.write_all(&vec![byte; size]).unwrap();
}

#[test]
fn test_parallel_scan_sizes_and_hierarchy() {
    let tmp = TempDir::new().unwrap();
    write_sized(&tmp.path().join("media/video.mp4"), 100_000, 0xAA);
    write_sized(&tmp.path().join("media/photo.png"), 25_000, 0xBB);
    write_sized(&tmp.path().join("docs/report.pdf"), 40_000, 0xCC);
    write_sized(&tmp.path().join("code/main.rs"), 5_000, 0xDD);

    let progress = ScanProgress::new();
    let tree = scan_path(tmp.path(), &ScanConfig::default(), &progress).unwrap();

    assert_eq!(tree.stats.total_files, 4);
    assert_eq!(tree.stats.total_dirs, 3);
    assert_eq!(tree.stats.total_logical_bytes, 170_000);

    // Largest child of root should be "media" (125,000 bytes)
    let root = tree.node(tree.root());
    let first_child = tree.node(root.children[0]);
    assert_eq!(first_child.name.as_ref(), "media");
    assert_eq!(first_child.logical_size, 125_000);

    // Top files ordering
    let top = tree.top_files(tree.root(), SizeMode::Logical, 2);
    assert_eq!(top.len(), 2);
    assert_eq!(tree.node(top[0]).name.as_ref(), "video.mp4");
    assert_eq!(tree.node(top[1]).name.as_ref(), "report.pdf");

    // Category & extension breakdown
    let cats = tree.category_breakdown(tree.root(), SizeMode::Logical);
    assert_eq!(cats[0].category, FileCategory::Video);
    let exts = tree.extension_breakdown(tree.root(), SizeMode::Logical);
    assert_eq!(exts[0].ext, ".mp4");
}

#[test]
fn test_mark_removed_updates_ancestors() {
    let tmp = TempDir::new().unwrap();
    write_sized(&tmp.path().join("sub/big.bin"), 60_000, 1);
    write_sized(&tmp.path().join("sub/small.bin"), 10_000, 2);

    let progress = ScanProgress::new();
    let mut tree = scan_path(tmp.path(), &ScanConfig::default(), &progress).unwrap();
    assert_eq!(tree.node(0).logical_size, 70_000);

    let big_id = tree.top_files(0, SizeMode::Logical, 1)[0];
    tree.mark_removed(big_id);

    assert_eq!(tree.node(0).logical_size, 10_000);
    assert_eq!(tree.stats.total_logical_bytes, 10_000);
    assert_eq!(tree.stats.total_files, 1);
}

#[test]
fn test_exact_blake3_duplicates_no_false_positives() {
    let tmp = TempDir::new().unwrap();
    // Exact duplicate pair (50 KiB each, identical content)
    write_sized(&tmp.path().join("a/copy1.dat"), 50_000, 0x42);
    write_sized(&tmp.path().join("b/copy2.dat"), 50_000, 0x42);
    // Same exact size (50 KiB) but different content -> MUST NOT be grouped as duplicate!
    write_sized(&tmp.path().join("c/different.dat"), 50_000, 0x99);
    // Unique smaller file
    write_sized(&tmp.path().join("d/unique.txt"), 12_000, 0x11);

    let sp = ScanProgress::new();
    let tree = scan_path(tmp.path(), &ScanConfig::default(), &sp).unwrap();

    let dp = DupProgress::new();
    let report = find_duplicates(&tree, 0, 10_000, &dp);

    assert_eq!(report.groups.len(), 1);
    assert_eq!(report.groups[0].files.len(), 2);
    assert_eq!(report.total_reclaimable_bytes, 50_000);
}

#[test]
fn test_exports_and_snapshot_diff() {
    let tmp = TempDir::new().unwrap();
    let data_dir = tmp.path().join("workspace");
    write_sized(&data_dir.join("alpha.zip"), 30_000, 7);
    write_sized(&data_dir.join("beta.log"), 10_000, 8);

    let tree1 = scan_path(&data_dir, &ScanConfig::default(), &ScanProgress::new()).unwrap();
    let snap1_path = tmp.path().join("snap1.json");
    export_json(&tree1, 0, &snap1_path).unwrap();
    export_csv(&tree1, 0, &tmp.path().join("report.csv")).unwrap();
    export_markdown(
        &tree1,
        0,
        SizeUnit::Binary,
        SizeMode::Logical,
        &tmp.path().join("report.md"),
    )
    .unwrap();
    export_html(
        &tree1,
        0,
        SizeUnit::Binary,
        SizeMode::Logical,
        &tmp.path().join("report.html"),
    )
    .unwrap();

    assert!(
        fs::read_to_string(tmp.path().join("report.html"))
            .unwrap()
            .contains("TreeLens")
    );
    assert!(
        fs::read_to_string(tmp.path().join("report.csv"))
            .unwrap()
            .contains("alpha.zip")
    );

    // Grow workspace by adding gamma.iso (80 KiB)
    write_sized(&data_dir.join("gamma.iso"), 80_000, 9);
    let tree2 = scan_path(&data_dir, &ScanConfig::default(), &ScanProgress::new()).unwrap();
    let snap2_path = tmp.path().join("snap2.json");
    export_json(&tree2, 0, &snap2_path).unwrap();

    let old = load_snapshot(&snap1_path).unwrap();
    let new = load_snapshot(&snap2_path).unwrap();
    let diff = diff_snapshots(&old, &new);

    assert_eq!(diff.net_delta, 80_000);
    assert!(
        diff.items
            .iter()
            .any(|i| i.path.ends_with("gamma.iso") && i.delta == 80_000)
    );
}

#[cfg(unix)]
#[test]
fn test_hardlink_deduplication() {
    let tmp = TempDir::new().unwrap();
    let orig = tmp.path().join("original.bin");
    let link = tmp.path().join("hardlink.bin");
    write_sized(&orig, 64_000, 0x55);
    fs::hard_link(&orig, &link).unwrap();

    let tree = scan_path(tmp.path(), &ScanConfig::default(), &ScanProgress::new()).unwrap();
    assert_eq!(tree.stats.total_logical_bytes, 64_000);
    assert_eq!(tree.stats.hardlink_dedup_count, 1);
}

#[test]
fn test_search_and_formatting() {
    let tmp = TempDir::new().unwrap();
    write_sized(&tmp.path().join("archive_2025.tar.gz"), 20_000, 1);
    write_sized(&tmp.path().join("notes.md"), 2_000, 2);

    let tree = scan_path(tmp.path(), &ScanConfig::default(), &ScanProgress::new()).unwrap();
    let filter = SearchFilter {
        query: "archive".to_string(),
        min_size: Some(10_000),
        ..Default::default()
    };
    let hits = tree.search(0, &filter, SizeMode::Logical, 50);
    assert_eq!(hits.len(), 1);
    assert_eq!(tree.node(hits[0]).name.as_ref(), "archive_2025.tar.gz");

    assert_eq!(format_bytes(1024, SizeUnit::Binary), "1.00 KiB");
    assert_eq!(format_bytes(1000, SizeUnit::Decimal), "1.00 KB");
    assert_eq!(format_count(1_234_567), "1,234,567");
    assert_eq!(format_percent(50, 200), "25.0%");
    assert_eq!(parse_size_filter("50MB"), Some(50_000_000));
    assert_eq!(parse_size_filter("2GiB"), Some(2 * 1024 * 1024 * 1024));
}

#[test]
fn test_all_languages_complete() {
    assert_eq!(Language::ALL.len(), 8);
    for lang in Language::ALL {
        assert_eq!(Language::from_code(lang.code()), Some(lang));
        let s = lang.strings();
        assert!(!s.app_tagline.is_empty());
        assert!(!s.scan_folder.is_empty());
        assert!(!s.trust_banner_body.is_empty());
        assert!(!s.about_body.is_empty());
        for bucket in s.age_buckets {
            assert!(!bucket.is_empty());
        }
    }
}
