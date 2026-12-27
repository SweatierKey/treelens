# TreeLens User Guide

## Launching TreeLens

### Desktop GUI Mode
Run `treelens` with no arguments to open the **Drives Overview**, or pass a folder directly to scan it immediately:

```bash
# Open Drives Overview
treelens

# Scan a specific folder immediately
treelens ~/Projects

# Force a specific UI language (en, it, es, fr, de, pt, nl, pl)
treelens --lang it ~/Downloads
```

## GUI Views & Workflow

1. **Drives Overview**: Displays all local disks with filesystem type, capacity bar, and quick shortcuts (`Home`, `Downloads`, `Documents`, `Desktop`), plus a custom path input box.
2. **Split View (Default)**: Combines the TreeSize-style sortable hierarchical directory tree on the left with a synchronized **Squarified Cushion Treemap** on the right.
   - Click any row or treemap tile to select and highlight it in both panes.
   - Double-click a directory (in the tree or treemap) to zoom in; use breadcrumbs, **Up**, or **Back** to navigate.
   - Right-click any item to **Zoom in**, **Show in File Manager**, **Open**, **Copy full path**, **Move to Trash**, or **Delete Permanently**.
3. **Treemap**: Full-window interactive cushion treemap. Toggle between **Color by File Type** and **Color by Folder**.
4. **Sunburst**: Concentric radial ring chart. Click any segment to drill down; click the center circle to go up one level.
5. **Top 100 Files**: Flat ranked list of the largest individual files in the current scope with quick Reveal and Trash buttons.
6. **Extensions**: Stacked category bar + sortable extension table. Click any extension (e.g., `.mp4`, `.zip`) to jump straight to a filtered view of those files.
7. **File Age**: Shows disk space grouped into 6 modification intervals (`< 7 days` through `> 2 years`) to uncover stale archives and caches.
8. **Duplicates**: On-demand exact duplicate finder powered by parallel BLAKE3 hashing. Configure minimum file size (e.g., `1MB`, `500KB`) and reclaim wasted space safely.
9. **Restricted**: Transparent audit log of every permission-denied or virtual-filesystem path skipped during the scan.

## Toolbar Toggles

| Control | Function |
| :--- | :--- |
| **Safe Mode** | Read-only lock — disables all Trash and Permanent Delete actions |
| **Logical / Allocated** | Switch between apparent file byte size and real disk cluster allocation |
| **Binary / Decimal** | Switch between IEC (`KiB / MiB / GiB`) and SI (`KB / MB / GB`) units |
| **Dark / Light** | Instant theme switcher |
| **Language** | Instant live switching across 8 languages |
| **Export** | Save standalone interactive **HTML**, **JSON** snapshot, **CSV**, or **Markdown** |

## Headless CLI Mode

TreeLens ships with a full terminal CLI in the exact same binary — ideal for SSH servers, cron audits, and scripting:

```bash
# Visual terminal tree + top 15 largest files
treelens scan /var/log --depth 3 --top 15

# Use allocated disk blocks and decimal units, stay on one filesystem
treelens scan / --allocated --decimal --same-fs --depth 2

# Find exact BLAKE3 duplicates >= 10MB and export an interactive HTML report
treelens scan ~/Media --duplicates 10MB --html media-report.html

# Save JSON snapshots over time and diff what grew!
treelens scan ~/Work --json snap-jan.json
# ... later ...
treelens scan ~/Work --json snap-feb.json
treelens diff snap-jan.json snap-feb.json
```
