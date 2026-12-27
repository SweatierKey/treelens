# Security Policy & Trust Model

TreeLens was created specifically for users who want a fast, modern disk space analyzer **without trusting closed-source binaries or granting unnecessary Administrator / root permissions**.

## Core Security Guarantees

1. **100% Offline — Zero Network Stack**
   - TreeLens contains **zero** HTTP clients, telemetry SDKs, analytics, update checkers, or socket-based networking crates.
   - Every CI build runs an automated **Zero-Network Trust Verification** job checking `cargo tree` to guarantee no networking/telemetry crates ever enter the dependency graph.
2. **Least-Privilege Execution (No Mandatory Elevation)**
   - TreeLens never requests UAC elevation on Windows or `sudo` on Linux/macOS.
   - Directories your user account cannot read are skipped gracefully, counted, and surfaced transparently in the **Restricted** tab.
3. **Safe Deletion by Default**
   - Default deletion moves items to your OS Trash / Recycle Bin (`trash` crate).
   - Permanent deletion requires an explicit secondary action and a dedicated confirmation modal showing the exact path and byte size.
   - **Safe Mode (Read-Only Protection)** in the top toolbar disables every destructive action completely.
4. **Memory Safety**
   - Written in safe Rust (`unsafe_code = "warn"` across the crate; the single minimal FFI call is Windows `GetCompressedFileSizeW` for accurate NTFS allocated cluster reporting).
5. **Reproducible Open-Source Builds**
   - Every release binary is compiled directly from public source by GitHub Actions and published with `SHA256SUMS.txt`.

## Supported Versions

| Version | Supported |
| :--- | :---: |
| `1.x` | Yes |

## Reporting a Vulnerability

If you discover a security issue (for example, a symlink traversal bug, path escaping issue in HTML export, or deletion guard bypass):

- **Do not** open a public GitHub issue with exploit details.
- Use GitHub **Private Vulnerability Reporting** (Security Advisories) on the repository, or contact the maintainers directly.
- We aim to acknowledge reports within 48 hours and publish a fix promptly.
