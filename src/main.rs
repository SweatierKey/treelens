#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use treelens::cli::{CliScanArgs, run_cli_diff, run_cli_scan};
use treelens::gui::{DemoCaptureConfig, run_gui};
use treelens::i18n::Language;

#[derive(Parser, Debug)]
#[command(
    name = "treelens",
    version,
    about = "TreeLens — Fast, trustworthy, open-source cross-platform disk space analyzer (GPL-3.0)",
    long_about = "TreeLens is an open-source, zero-telemetry replacement for TreeSize written in pure Rust.\nRun without arguments to open the native desktop GUI, or use `treelens scan <PATH>` for fast CLI reports."
)]
struct Cli {
    /// Optional folder or drive path to scan immediately when launching the GUI
    #[arg(value_name = "PATH")]
    path: Option<PathBuf>,

    /// UI language code (en, it, es, fr, de, pt, nl, pl). Auto-detects system locale if omitted.
    #[arg(long, value_name = "CODE")]
    lang: Option<String>,

    /// Internal hidden mode to capture scripted screenshots/frames into a directory
    #[arg(long, hide = true, value_name = "OUT_DIR")]
    demo_capture: Option<PathBuf>,

    /// Target scan directory used during `--demo-capture`
    #[arg(long, hide = true, value_name = "SCAN_DIR")]
    demo_target: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scan a path in headless terminal mode and print a tree + optional reports
    Scan {
        /// Directory or file to scan
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Maximum tree depth to display in terminal output
        #[arg(short, long, default_value_t = 3)]
        depth: usize,

        /// Number of largest files to list (0 disables)
        #[arg(short, long, default_value_t = 10)]
        top: usize,

        /// Display decimal SI units (KB/MB/GB) instead of binary (KiB/MiB/GiB)
        #[arg(long)]
        decimal: bool,

        /// Sort and report by allocated disk space instead of logical byte size
        #[arg(long)]
        allocated: bool,

        /// Stay on the same filesystem / mount point
        #[arg(short = 'x', long)]
        same_fs: bool,

        /// Do not skip virtual filesystems (/proc, /sys, /dev)
        #[arg(long)]
        no_skip_virtual: bool,

        /// Follow symbolic links
        #[arg(long)]
        follow_symlinks: bool,

        /// Exclude hidden files and folders
        #[arg(long)]
        no_hidden: bool,

        /// Also scan for exact BLAKE3 duplicates above this size (e.g., "1MB", "500KB")
        #[arg(long, value_name = "MIN_SIZE")]
        duplicates: Option<String>,

        /// Export full JSON snapshot to a file
        #[arg(long, value_name = "FILE")]
        json: Option<PathBuf>,

        /// Export CSV table to a file
        #[arg(long, value_name = "FILE")]
        csv: Option<PathBuf>,

        /// Export standalone interactive HTML report to a file
        #[arg(long, value_name = "FILE")]
        html: Option<PathBuf>,

        /// Export Markdown summary report to a file
        #[arg(long, value_name = "FILE")]
        md: Option<PathBuf>,

        /// Override parallel worker thread count
        #[arg(short = 'j', long)]
        threads: Option<usize>,
    },
    /// Compare two saved JSON snapshots to track disk space growth or cleanup
    Diff {
        /// Path to the older JSON snapshot
        old_snapshot: PathBuf,
        /// Path to the newer JSON snapshot
        new_snapshot: PathBuf,
        /// Display decimal SI units (KB/MB/GB)
        #[arg(long)]
        decimal: bool,
    },
}

fn main() {
    // When built with windows_subsystem = "windows", re-attach to parent console
    // if invoked from a terminal (PowerShell/CMD) so CLI output and --help work seamlessly.
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        #[allow(unsafe_code)]
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    let cli = Cli::parse();

    let result = match cli.command {
        Some(Commands::Scan {
            path,
            depth,
            top,
            decimal,
            allocated,
            same_fs,
            no_skip_virtual,
            follow_symlinks,
            no_hidden,
            duplicates,
            json,
            csv,
            html,
            md,
            threads,
        }) => run_cli_scan(CliScanArgs {
            path,
            depth,
            top,
            decimal,
            allocated,
            same_fs,
            no_skip_virtual,
            follow_symlinks,
            no_hidden,
            duplicates,
            export_json: json,
            export_csv: csv,
            export_html: html,
            export_md: md,
            threads,
        }),
        Some(Commands::Diff {
            old_snapshot,
            new_snapshot,
            decimal,
        }) => run_cli_diff(&old_snapshot, &new_snapshot, decimal),
        None => {
            let lang = cli
                .lang
                .as_deref()
                .and_then(Language::from_code)
                .unwrap_or_else(Language::detect_system);

            let demo_cfg = cli.demo_capture.map(|output_dir| DemoCaptureConfig {
                output_dir,
                demo_scan_path: cli
                    .demo_target
                    .clone()
                    .or_else(|| cli.path.clone())
                    .unwrap_or_else(|| PathBuf::from(".")),
            });

            run_gui(cli.path, lang, demo_cfg)
        }
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}
