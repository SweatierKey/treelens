<p align="center">
  <img src="docs/media/banner.svg" alt="TreeLens — Fast, Trustworthy, Open-Source Disk Space Analyzer in Pure Rust" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-10B981?style=for-the-badge" alt="License: GPL-3.0"></a>
  <a href="https://github.com/SweatierKey/treelens/actions/workflows/ci.yml"><img src="https://img.shields.io/badge/CI-Win%20%7C%20Linux%20%7C%20macOS-06B6D4?style=for-the-badge&logo=githubactions&logoColor=white" alt="Cross-Platform CI"></a>
  <img src="https://img.shields.io/badge/Rust-Pure%20Rust-F97316?style=for-the-badge&logo=rust&logoColor=white" alt="Pure Rust">
  <img src="https://img.shields.io/badge/Network%20Stack-Zero%20(100%25%20Offline)-059669?style=for-the-badge" alt="Zero Telemetry">
  <img src="https://img.shields.io/badge/Languages-8%20Built--in-6366F1?style=for-the-badge" alt="8 Languages">
</p>

<p align="center">
  <strong>TreeLens</strong> is a blazing-fast, 100% offline, open-source, cross-platform disk space analyzer written from scratch in pure Rust.<br>
  Built as a trustworthy, modern <strong>GPL-3.0 replacement for TreeSize</strong> — with zero telemetry, zero network dependencies, and no mandatory Administrator or root privileges.
</p>

---

## Live Demo

<p align="center">
  <img src="docs/media/demo.gif" alt="TreeLens Interactive Walkthrough Demo" width="94%">
</p>

<p align="center">
  <em>Full HD walkthrough video also available in <a href="docs/media/demo.mp4"><code>docs/media/demo.mp4</code></a>.</em>
</p>

---

## Why TreeLens?

Traditional disk analyzers like **TreeSize** are closed-source and push users to grant Administrator/UAC elevation just to see what is filling up a drive. **TreeLens** takes the opposite approach:

| Principle | How TreeLens Enforces It |
| :--- | :--- |
| **100% Auditable Open Source** | Licensed under **GNU GPL v3.0** (`GPL-3.0-only`). Every line of Rust is public and reproducibly built via GitHub Actions with SHA-256 checksums. |
| **Zero Network Stack** | No HTTP clients, no telemetry, no update pings, no analytics. Our CI runs an automated **Zero-Network Trust Verification** job checking `cargo tree` on every commit. |
| **Least-Privilege by Design** | Never forces UAC or `sudo`. Unreadable system directories are skipped gracefully and listed transparently in the **Restricted** tab. Virtual pseudo-filesystems (`/proc`, `/sys`, `/dev`) are excluded automatically. |
| **Safe Deletion & Read-Only Mode** | **Move to Trash / Recycle Bin** is the safe default, permanent deletion requires explicit confirmation, and a one-click **Safe Mode (`[RO]`)** toolbar toggle locks out all deletion actions entirely. |
| **Zero C `-dev` Build Dependencies** | Pure Rust desktop GUI (`eframe` + `egui` + `glow`) and native file dialogs (`rfd` + `xdg-portal`) compile cleanly out-of-the-box on Windows, Linux, and macOS. |

---

## Feature Highlights

- **Parallel Multi-Threaded Scanner**: Work-stealing Rayon traversal into a compact arena tree (`u32` `NodeId` + interned extensions) with live progress, cancellation, **logical vs. allocated** disk-block metrics, and **hardlink deduplication** so backups are never double-counted.
- **TreeSize-Style Split View**: Sortable, virtualized hierarchical directory table with heat-gradient `% Parent` bars synchronized in real time with a **Bruls-Huizing-van Wijk Squarified Cushion Treemap**.
- **Interactive Sunburst (Rings) Chart**: Concentric radial breakdown (Filelight / Baobab style) with hover inspection and click-to-zoom drill-down.
- **Top 100 Largest Files**: Instant global ranking of the heaviest files in any scanned branch with one-click Reveal and Trash actions.
- **File Extensions & Semantic Categories**: Stacked category bar + sortable extension table — click any extension (`.mp4`, `.qcow2`, `.zip`) to filter the tree immediately.
- **File Age Distribution**: Spot forgotten multi-gigabyte archives across 6 modification age buckets (`< 7 days` to `> 2 years`).
- **Exact Duplicate File Finder (BLAKE3)**: High-speed 3-stage pipeline (exact size → partial 16 KiB BLAKE3 → full streaming BLAKE3) with zero false positives and reclaimable-space totals.
- **Offline Reports & Snapshot Diffing**: Export standalone interactive **HTML**, **JSON**, **CSV**, and **Markdown** reports, and compare saved JSON snapshots (`treelens diff old.json new.json`) to track storage growth over time.
- **Dual GUI + Headless CLI**: Launch the native desktop app or run `treelens scan <PATH>` over SSH from the exact same single binary.
- **Dark & Light Themes + 8 Built-in Languages**: Switch themes, units (`KiB/MiB/GiB` vs `KB/MB/GB`), and UI language live without restarting.

---

## Screenshots

### Split View — Sortable Tree Table + Synchronized Squarified Treemap (Dark Theme)
<p align="center">
  <img src="docs/media/screenshot-dark-treemap.png" alt="TreeLens Split View with Tree Table and Squarified Treemap" width="96%">
</p>

### Multilingual UI & Light Theme (Italiano + Safe Mode Enabled)
<p align="center">
  <img src="docs/media/screenshot-light-italian.png" alt="TreeLens Light Theme in Italian with Safe Mode" width="96%">
</p>

### Interactive Sunburst Chart & Top 100 Largest Files
<table>
  <tr>
    <td width="50%">
      <img src="docs/media/screenshot-sunburst.png" alt="Sunburst Chart" width="100%">
      <p align="center"><strong>Concentric Sunburst (Rings) Chart</strong></p>
    </td>
    <td width="50%">
      <img src="docs/media/screenshot-top-files.png" alt="Top 100 Largest Files" width="100%">
      <p align="center"><strong>Top 100 Largest Files</strong></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/media/screenshot-extensions.png" alt="Extensions and Categories Breakdown" width="100%">
      <p align="center"><strong>Extensions &amp; Categories Breakdown</strong></p>
    </td>
    <td width="50%">
      <img src="docs/media/screenshot-duplicates.png" alt="BLAKE3 Exact Duplicate Finder" width="100%">
      <p align="center"><strong>Exact Duplicate Finder (BLAKE3)</strong></p>
    </td>
  </tr>
</table>

### Drives Overview & Privacy Guarantee
<p align="center">
  <img src="docs/media/screenshot-drives-home.png" alt="Drives Overview and Privacy Guarantee" width="96%">
</p>

---

## Comparison with Other Disk Analyzers

| Feature | **TreeLens** | TreeSize Free | TreeSize Pro | WizTree | Baobab | QDirStat |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **License** | **GPL-3.0 (FOSS)** | Proprietary | Paid Subscription | Proprietary | GPL-2.0 | GPL-2.0 |
| **Cross-Platform (Win / Linux / macOS)** | **Yes (All 3)** | Windows only | Windows only | Windows only | Linux only | Linux primary |
| **Zero Network / Telemetry Guarantee** | **Yes (CI-verified)** | No | No | No | Yes | Yes |
| **No Mandatory Admin Rights** | **Yes (+ Restricted Log)** | Often prompts UAC | Often prompts UAC | Requires Admin for MFT | Yes | Yes |
| **Tree View + Squarified Treemap** | **Yes (Synchronized)** | Basic | Yes | Yes | Treemap only | Yes |
| **Sunburst (Rings) Chart** | **Yes** | No | Pie/Bar | No | Yes | No |
| **Top 100 Files & Extensions Breakdown** | **Yes** | Limited | Yes | Yes | No | Partial |
| **File Age Distribution** | **Yes** | No | Yes | No | No | No |
| **Exact Duplicate Finder (BLAKE3)** | **Yes** | No | Yes | Yes | No | No |
| **Safe Mode (Read-Only Lock)** | **Yes** | No | No | No | No | No |
| **Headless CLI + Snapshot Diff** | **Yes (Same Binary)** | No | CLI separate | Export only | No | No |
| **Multilingual UI (Live Switching)** | **Yes (8 Languages)** | Yes | Yes | Yes | System locale | System locale |

---

## Multilingual Support (i18n)

TreeLens auto-detects your operating system locale at startup and lets you switch languages live from the top toolbar or via `--lang <code>`:

| Code | Language | Status |
| :---: | :--- | :---: |
| `en` | **English** | Complete |
| `it` | **Italiano** | Complete |
| `es` | **Español** | Complete |
| `fr` | **Français** | Complete |
| `de` | **Deutsch** | Complete |
| `pt` | **Português** | Complete |
| `nl` | **Nederlands** | Complete |
| `pl` | **Polski** | Complete |

Want to add another language? All translation keys are checked at compile time — see [docs/TRANSLATING.md](docs/TRANSLATING.md).

---

## Installation

### Pre-Built Native Releases
Download the latest release for your OS from the [Releases](https://github.com/SweatierKey/treelens/releases) page and verify integrity against `SHA256SUMS.txt`:

| Operating System | Recommended Format | Additional Formats |
| :--- | :--- | :--- |
| **Windows (`x86_64`)** | `treelens-windows-x86_64.zip` *(portable `treelens.exe`, zero UAC)* | — |
| **Linux (`x86_64`)** | `TreeLens-linux-x86_64.AppImage` *(universal portable, no root)* | `treelens-linux-x86_64.deb` · `treelens-linux-x86_64.tar.gz` |
| **macOS (`arm64` + `x86_64`)** | `TreeLens-macos-universal.dmg` *(`TreeLens.app` Universal Binary)* | `treelens-macos-universal.tar.gz` |

### Build from Source (Rust >= 1.95)
TreeLens requires **no C `-dev` libraries** on Linux, Windows, or macOS:

```bash
git clone https://github.com/SweatierKey/treelens.git
cd treelens
cargo build --release
./target/release/treelens
```

---

## Usage (GUI & Headless CLI)

```bash
# Launch Desktop GUI (Drives Overview)
treelens

# Launch Desktop GUI scanning a specific folder in Italian
treelens --lang it ~/Downloads

# Headless CLI scan with terminal bars, top 10 files, and BLAKE3 duplicate check
treelens scan /path/to/folder --depth 3 --top 10 --duplicates 1MB

# Export standalone offline reports (HTML, JSON, CSV, Markdown)
treelens scan ~/Work --html report.html --json snap-today.json --csv files.csv

# Compare two JSON snapshots over time to see what grew or shrank
treelens diff snap-last-month.json snap-today.json
```

Example terminal output:

```text
TreeLens v1.0.0 — Disk Usage Report
Path:      /workspace/demo
Logical:   265.7 MiB  |  Allocated: 265.7 MiB
Items:     36 files, 24 folders  |  Time: 2 ms  |  Skipped: 1 (1 restricted)
──────────────────────────────────────────────────────────────────────────────
 78.32 MiB  29.5% [█████░░░░░░░░░░░] ├── Videos/
 33.20 MiB  12.5% [██░░░░░░░░░░░░░░] │   ├── 4K_Drone_Alps_Master.mp4
 21.97 MiB   8.3% [█░░░░░░░░░░░░░░░] │   ├── Conference_Keynote_2026.mkv
 50.39 MiB  19.0% [███░░░░░░░░░░░░░] ├── VirtualMachines/
 27.34 MiB  10.3% [██░░░░░░░░░░░░░░] │   ├── Ubuntu_24_04_Dev.qcow2
 39.75 MiB  15.0% [██░░░░░░░░░░░░░░] ├── Backups/
```

---

## Documentation

- [User Guide](docs/USER_GUIDE.md) — Complete walkthrough of GUI views, keyboard controls, exports, and CLI flags.
- [Architecture Overview](docs/ARCHITECTURE.md) — Arena memory layout, parallel scanner, squarified treemap, sunburst tessellation, and BLAKE3 pipeline.
- [Security & Trust Model](docs/SECURITY_AND_TRUST.md) — Zero-network verification, least-privilege scanning, and safe deletion architecture.
- [Translating TreeLens](docs/TRANSLATING.md) — Guide to adding or improving translations.
- [Contributing](CONTRIBUTING.md) • [Security Policy](SECURITY.md) • [Code of Conduct](CODE_OF_CONDUCT.md) • [Changelog](CHANGELOG.md)

---

## License

TreeLens is free software licensed under the **GNU General Public License v3.0 (`GPL-3.0-only`)**. See [LICENSE](LICENSE) for the full text.
