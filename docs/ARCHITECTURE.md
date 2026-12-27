# TreeLens Architecture

TreeLens is structured as a single, self-contained Rust codebase powering both the native cross-platform desktop GUI (`eframe` + `egui` over OpenGL/`glow`) and the scriptable headless CLI (`clap`).

## High-Level System Architecture

```mermaid
flowchart TD
    Entry["main.rs (clap CLI / GUI router)"] --> GUI["Native Desktop GUI (src/gui/)"]
    Entry --> CLI["Headless CLI Mode (src/cli/)"]

    GUI --> I18N["Compile-Time i18n (8 Languages)"]
    GUI --> Views["Synchronized Views"]
    Views --> TreeView["Sortable Tree Table"]
    Views --> Treemap["Squarified Cushion Treemap"]
    Views --> Sunburst["Concentric Sunburst Chart"]
    Views --> Analytics["Top 100 / Extensions / Age / Duplicates / Restricted"]

    GUI --> Core["Core Engine (src/core/)"]
    CLI --> Core

    Core --> Scanner["Parallel Rayon Scanner"]
    Core --> Model["Compact Arena ScanTree"]
    Core --> Drives["Volume Discovery (sysinfo disk-only)"]
    Core --> Dup["3-Stage BLAKE3 Duplicate Finder"]
    Core --> Export["Export (HTML/JSON/CSV/MD) & Diff"]
    Core --> Actions["Safe FS Actions (Trash / Reveal / Guard)"]
```

## Memory Efficiency: Arena-Allocated `ScanTree`

Instead of heap-allocating pointer-heavy `Rc<RefCell<Node>>` trees, TreeLens flattens every scan into a contiguous `Vec<Node>` indexed by compact `u32` `NodeId`s:

- **Zero reference cycles**, instant drop/deallocation when starting a new scan.
- **Interned Extensions (`ExtensionTable`)**: Every unique lowercase file extension (`.mp4`, `.rs`, `.zip`) is stored once and referenced via a `u16` `ext_id`, cutting per-file memory overhead and making extension/category aggregation `O(N)` with flat array indexing.
- **Lock-Free Parallel Traversal**: Worker threads build independent recursive `TempNode` subtrees via Rayon work-stealing with **zero contention** on node allocation. The single shared `seen_inodes` set is touched *only* for files with `nlink > 1` (hardlinks).

## Visualization Algorithms

### 1. Bruls-Huizing-van Wijk Squarified Cushion Treemap (`src/gui/treemap.rs`)
- Recursively partitions each directory rectangle by adding items to the active strip along the shorter bounding side until the worst aspect ratio stops improving.
- Renders folder header frames + nested child blocks with subtle specular top-left bevels for 3D visual separation.
- Supports live toggling between **Color by File Category** (Video, Image, Archive, Code, Disk Image, etc.) and **Color by Folder Branch**.

### 2. Concentric Sunburst / Rings Chart (`src/gui/sunburst.rs`)
- Computes angular sweeps proportional to child sizes up to 4 concentric rings deep.
- Tessellates smooth radial triangle-strip `egui::Mesh` geometry with polar-coordinate hit-testing for crisp 60+ FPS hover highlighting and click-to-zoom navigation.

### 3. Virtualized Explorer Tree Table (`src/gui/tree_view.rs`)
- Uses `ScrollArea::show_rows` virtualization so directories with tens of thousands of entries render only the visible viewport slice.
- Supports multi-column sorting (`Name`, `Size`, `Allocated`, `% Parent`, `Files`, `Folders`, `Last Modified`), live filtering by substring/min-size/extension, and instant `mark_removed()` subtree updates after trashing an item without re-scanning disk.

## 3-Stage Exact Duplicate Engine (`src/core/duplicates.rs`)

```mermaid
flowchart LR
    S0["All files >= min_size"] --> S1["Stage 1: Group by exact byte length"]
    S1 -->|"len >= 2"| S2["Stage 2: Parallel partial BLAKE3 (head 8 KiB + tail 8 KiB)"]
    S2 -->|"collisions"| S3["Stage 3: Parallel full streaming BLAKE3 hash"]
    S3 --> Out["Zero-False-Positive Duplicate Groups"]
```

## Pure-Rust Cross-Platform Rendering Stack

TreeLens uses `eframe` with the `glow` (OpenGL/GLES) backend and `rfd` with `xdg-portal` on Linux — requiring **zero C `-dev` system libraries** to build from source on Linux, Windows, or macOS.
