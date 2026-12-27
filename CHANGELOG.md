# Changelog

All notable changes to **TreeLens** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.1] - 2026-12-27

### Added
- **Armored Multi-OS Release CD Pipeline**: Automated pre-flight verification gate (fmt, clippy, tests, Zero-Network check, Cargo Security Audit) followed by native packaging for all three desktop operating systems:
  - **Windows (`x86_64`)**: Portable `treelens-windows-x86_64.zip` with embedded application icon (`assets/icon.ico`) and version metadata via `build.rs`.
  - **Linux (`x86_64`)**: Universal `TreeLens-linux-x86_64.AppImage`, Debian/Ubuntu `treelens-linux-x86_64.deb`, and portable `treelens-linux-x86_64.tar.gz`.
  - **macOS (Universal `arm64` + `x86_64`)**: Native `TreeLens-macos-universal.dmg` (`TreeLens.app` bundle with `.icns` icon and ad-hoc signing) plus `treelens-macos-universal.tar.gz`.
  - Automated `SHA256SUMS.txt` integrity manifest published to GitHub Releases.

### Improved
- **Windows Native UX**: Launch GUI directly without flashing a background console window (`windows_subsystem = "windows"`) while automatically re-attaching to the parent terminal (`AttachConsole`) when used in CLI mode.
- **Windows Path Formatting**: Strip verbatim `\\?\` NTFS prefixes from canonicalized paths for clean UI display and seamless `explorer /select,` integration.

## [1.0.0] - 2026-12-27

### Added
- **Multi-threaded Parallel Scanner (`src/core/scanner.rs`)**: Lock-free Rayon work-stealing directory traversal with compact arena tree allocation (`u32` `NodeId`), atomic real-time progress reporting, cancellation, hardlink deduplication, virtual filesystem protection (`/proc`, `/sys`, `/dev`), and logical + allocated disk-size accounting.
- **Least-Privilege Transparency**: Never demands Administrator/root rights; unreadable paths are gracefully skipped and listed in the **Restricted** tab.
- **TreeSize-Style Split View (`src/gui/tree_view.rs`, `src/gui/treemap.rs`)**: Sortable expandable tree table with inline heat-gradient bars synchronized with an interactive Bruls-Huizing-van Wijk **Squarified Cushion Treemap**.
- **Interactive Sunburst (Rings) Chart (`src/gui/sunburst.rs`)**: Concentric radial storage visualization with hover details and click-to-zoom navigation.
- **Analytics Suite (`src/gui/analytics.rs`)**:
  - **Top 100 Largest Files** flat ranked table with instant Reveal & Trash actions.
  - **File Extensions & Semantic Categories** breakdown with stacked bar chart and click-to-filter.
  - **File Age Distribution** chart across 6 modification intervals.
  - **Exact Duplicate File Finder (BLAKE3)** using 3-stage size → partial hash → full BLAKE3 cryptographic verification.
- **Safety & Protection**: OS Trash / Recycle Bin default deletion, guarded Permanent Delete confirmation modal, and one-click **Safe Mode (Read-Only)** toolbar toggle.
- **Export & Snapshot Diffing (`src/core/export.rs`)**: Export offline reports to **HTML**, **JSON**, **CSV**, and **Markdown**, plus CLI snapshot diffing (`treelens diff old.json new.json`).
- **Headless CLI Mode (`src/cli/mod.rs`)**: Same single binary runs as a scriptable terminal analyzer (`treelens scan <PATH>`).
- **8 Built-in Languages (`src/i18n/`)**: English, Italiano, Español, Français, Deutsch, Português, Nederlands, and Polski with live switching and automatic system locale detection.
- **Themes & Units**: Dark Slate & Crisp Light themes, Binary (`KiB/MiB/GiB`) & Decimal (`KB/MB/GB`) unit toggle, Logical & Allocated size toggle.
