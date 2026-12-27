# Contributing to TreeLens

Thank you for your interest in contributing to **TreeLens**! Whether you are fixing a bug, adding a new visualization, optimizing scanner performance, or contributing a new translation, your help is welcome.

## Project Principles

All contributions must preserve TreeLens's core guarantees:

- **Zero network / telemetry dependencies** — TreeLens must remain 100% offline.
- **Least-privilege by default** — never force Administrator/root elevation.
- **Cross-platform compatibility** — keep Windows, Linux, and macOS first-class targets.
- **GPL-3.0-only licensing** — all contributions are licensed under GNU GPL v3.0.

## Development Setup

1. Install a recent Rust toolchain (`rustc >= 1.95`, via [rustup](https://rustup.rs/) or a standalone portable archive).
2. Clone the repository and run tests:

```bash
git clone https://github.com/SweatierKey/treelens.git
cd treelens
cargo test --all-targets
```

3. Run the desktop GUI or headless CLI locally:

```bash
# Desktop GUI
cargo run --release

# Headless CLI scan
cargo run --release -- scan . --depth 3 --top 10
```

## Code Quality Checks

Before opening a Pull Request, please verify all checks pass locally:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

## Adding a Translation

TreeLens uses a compile-time-verified translation table in `src/i18n/`, making it impossible to ship missing keys. See [docs/TRANSLATING.md](docs/TRANSLATING.md) for a step-by-step guide.

## Pull Request Workflow

1. Fork the repository and create a descriptive feature branch (`feat/...`, `fix/...`, `i18n/...`).
2. Keep commits focused and well-explained.
3. Add or update unit/integration tests in `tests/integration_tests.rs`.
4. Open a Pull Request using the repository template.
