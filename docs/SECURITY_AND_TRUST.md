# Security, Privacy & Least-Privilege Model

## Why Replace Closed-Source Disk Analyzers?

Many legacy Windows disk analyzers (including proprietary tools like TreeSize) suffer from two structural trust problems:

1. **Opaque Binaries**: Closed-source executables cannot be independently audited for telemetry, network callbacks, or bundled components.
2. **Forced Privilege Escalation**: Prompting for Administrator / UAC elevation to scan drives gives an unverified binary full read/write access to the entire operating system.

## How TreeLens Eliminates Both Risks

### 1. Zero Network Stack (Verified in CI)
TreeLens does not perform update checks, crash reporting, usage telemetry, or network I/O of any kind. You can audit this locally at any time:

```bash
cargo tree --prefix none | grep -E "^(reqwest|hyper|ureq|curl|surf|isahc|tungstenite|sentry) "
```

This command returns **empty** (and our GitHub Actions `zero-network-audit` job fails the build if any networking crate ever appears in the dependency graph).

### 2. Least-Privilege Scanning
When you scan `/` on Linux/macOS or `C:\` on Windows under your normal unprivileged user account:

- TreeLens reads every directory your account has permission to inspect.
- Whenever the OS returns `EACCES` / `ERROR_ACCESS_DENIED`, TreeLens records the path with reason `PermissionDenied` and continues without crashing or prompting for UAC/`sudo`.
- Virtual Linux kernel filesystems (`/proc`, `/sys`, `/dev`) are skipped automatically by default so scans never stall on virtual pseudo-files like `/proc/kcore`.
- The status bar displays a clickable **`N restricted skipped`** indicator that opens the **Restricted** tab showing every skipped path transparently.

### 3. Defense-in-Depth Against Accidental Deletion
- **Safe Mode (`[RO]`)**: Toggleable from the top toolbar; disables Trash and Permanent Delete across the Tree View, Top 100 Files, and Duplicate Finder.
- **Trash First**: Standard deletion always uses the OS Trash / Recycle Bin (`trash` crate) with a confirmation dialog displaying the exact full path and size.
- **Guarded Permanent Delete**: Explicitly separated, highlighted in red, and requires confirmation before invoking filesystem removal.
- **No Symlink Following by Default**: Symbolic links are never traversed during scanning or deletion, preventing symlink-escape accidents and infinite directory cycles.
