pub mod analytics;
pub mod icon;
pub mod sunburst;
pub mod theme;
pub mod tree_view;
pub mod treemap;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Ui, Vec2, ViewportCommand};

use crate::core::actions::{delete_permanently, move_to_trash, open_item, reveal_in_file_manager};
use crate::core::drives::{DriveInfo, discover_drives};
use crate::core::duplicates::{DupProgress, DuplicateReport, find_duplicates};
use crate::core::export::{export_csv, export_html, export_json, export_markdown};
use crate::core::format::{
    SizeMode, SizeUnit, format_bytes, format_count, format_duration_ms, format_percent,
    parse_size_filter,
};
use crate::core::model::{NodeId, ScanTree, SearchFilter, SortColumn};
use crate::core::scanner::{ScanConfig, ScanProgress, scan_path};
use crate::gui::analytics::{
    show_age_view, show_duplicates_view, show_extensions_view, show_skipped_view, show_top_files,
};
use crate::gui::sunburst::show_sunburst;
use crate::gui::theme::{AppTheme, Palette, heat_bar_color};
use crate::gui::tree_view::{NodeAction, show_tree_view};
use crate::gui::treemap::{TreemapColorMode, show_treemap};
use crate::i18n::{Language, Strings};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    SplitView,
    Treemap,
    Sunburst,
    TopFiles,
    Extensions,
    FileAge,
    Duplicates,
    Skipped,
}

#[derive(Debug, Clone)]
enum PendingConfirm {
    Trash(NodeId),
    Delete(NodeId),
}

struct RunningScan {
    target: PathBuf,
    progress: Arc<ScanProgress>,
    rx: Receiver<Result<ScanTree, String>>,
    started: Instant,
}

struct RunningDup {
    progress: Arc<DupProgress>,
    rx: Receiver<DuplicateReport>,
}

/// Optional scripted screenshot/video capture harness triggered via `--demo-capture`.
pub struct DemoCaptureConfig {
    pub output_dir: PathBuf,
    pub demo_scan_path: PathBuf,
}

struct DemoRunner {
    output_dir: PathBuf,
    demo_scan_path: PathBuf,
    stage: usize,
    wait_frames: usize,
    pending_save: Option<Arc<std::sync::atomic::AtomicBool>>,
}

pub struct TreeLensApp {
    language: Language,
    theme: AppTheme,
    theme_applied: bool,
    size_unit: SizeUnit,
    size_mode: SizeMode,
    safe_mode: bool,
    scan_config: ScanConfig,

    // Drives / Home screen
    drives: Vec<DriveInfo>,
    custom_path: String,

    // Active scan state
    tree: Option<ScanTree>,
    running_scan: Option<RunningScan>,
    focus_root: NodeId,
    history: Vec<NodeId>,
    selected: Option<NodeId>,
    expanded: HashSet<NodeId>,
    sort_col: SortColumn,
    sort_asc: bool,

    // Filter
    filter: SearchFilter,
    min_size_text: String,

    // Views & sub-panels
    active_tab: ActiveTab,
    treemap_color_mode: TreemapColorMode,

    // Duplicates state
    dup_min_size: String,
    dup_report: Option<DuplicateReport>,
    running_dup: Option<RunningDup>,

    // Modals & status
    pending_confirm: Option<PendingConfirm>,
    show_options_modal: bool,
    show_about_modal: bool,
    status_message: Option<(String, Instant)>,

    // Optional automated screenshot/demo recorder
    demo: Option<DemoRunner>,
}

impl TreeLensApp {
    pub fn new(
        initial_path: Option<PathBuf>,
        language: Language,
        demo_cfg: Option<DemoCaptureConfig>,
    ) -> Self {
        let mut app = Self {
            language,
            theme: AppTheme::Dark,
            theme_applied: false,
            size_unit: SizeUnit::Binary,
            size_mode: SizeMode::Logical,
            safe_mode: false,
            scan_config: ScanConfig::default(),
            drives: discover_drives(),
            custom_path: String::new(),
            tree: None,
            running_scan: None,
            focus_root: 0,
            history: Vec::new(),
            selected: None,
            expanded: HashSet::new(),
            sort_col: SortColumn::Size,
            sort_asc: false,
            filter: SearchFilter::default(),
            min_size_text: String::new(),
            active_tab: ActiveTab::SplitView,
            treemap_color_mode: TreemapColorMode::ByCategory,
            dup_min_size: "100KB".to_string(),
            dup_report: None,
            running_dup: None,
            pending_confirm: None,
            show_options_modal: false,
            show_about_modal: false,
            status_message: None,
            demo: demo_cfg.map(|c| DemoRunner {
                output_dir: c.output_dir,
                demo_scan_path: c.demo_scan_path,
                stage: 0,
                wait_frames: 6,
                pending_save: None,
            }),
        };

        if let Some(p) = initial_path {
            app.start_scan(p);
        }
        app
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = Some((msg.into(), Instant::now()));
    }

    fn start_scan(&mut self, path: PathBuf) {
        if let Some(ref run) = self.running_scan {
            run.progress.request_cancel();
        }
        self.dup_report = None;
        self.running_dup = None;
        self.filter = SearchFilter::default();
        self.min_size_text.clear();

        let progress = ScanProgress::new();
        let p_bg = progress.clone();
        let cfg = self.scan_config.clone();
        let target_bg = path.clone();
        let (tx, rx) = mpsc::channel();

        std::thread::spawn(move || {
            let res = scan_path(&target_bg, &cfg, &p_bg);
            let _ = tx.send(res);
        });

        self.running_scan = Some(RunningScan {
            target: path,
            progress,
            rx,
            started: Instant::now(),
        });
    }

    fn start_dup_scan(&mut self) {
        let Some(ref tree) = self.tree else {
            return;
        };
        let min_bytes = parse_size_filter(&self.dup_min_size).unwrap_or(100_000);
        let progress = DupProgress::new();
        let p_bg = progress.clone();
        let tree_clone = tree.clone();
        let root = self.focus_root;
        let (tx, rx) = mpsc::channel();

        std::thread::spawn(move || {
            let report = find_duplicates(&tree_clone, root, min_bytes, &p_bg);
            let _ = tx.send(report);
        });

        self.running_dup = Some(RunningDup { progress, rx });
    }

    fn zoom_to(&mut self, target: NodeId) {
        if target != self.focus_root {
            self.history.push(self.focus_root);
            self.focus_root = target;
            self.selected = None;
            self.expanded.clear();
            // Auto-expand largest child for instant visual richness
            if let Some(ref tree) = self.tree
                && let Some(&first) = tree.node(target).children.first()
                && tree.node(first).is_dir
            {
                self.expanded.insert(first);
            }
        }
    }

    fn go_up(&mut self) {
        if let Some(ref tree) = self.tree
            && let Some(parent) = tree.node(self.focus_root).parent
        {
            self.history.push(self.focus_root);
            self.focus_root = parent;
            self.selected = None;
        }
    }

    fn go_back(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.focus_root = prev;
            self.selected = None;
        }
    }

    fn handle_node_action(&mut self, act: NodeAction, ctx: &egui::Context) {
        let strings = self.language.strings();
        match act {
            NodeAction::Select(id) => {
                self.selected = Some(id);
            }
            NodeAction::ZoomInto(id) => {
                self.zoom_to(id);
            }
            NodeAction::Reveal(id) => {
                if let Some(ref tree) = self.tree {
                    let path = tree.full_path(id);
                    if let Err(e) = reveal_in_file_manager(&path) {
                        self.set_status(e);
                    }
                }
            }
            NodeAction::Open(id) => {
                if let Some(ref tree) = self.tree {
                    let path = tree.full_path(id);
                    if let Err(e) = open_item(&path) {
                        self.set_status(e);
                    }
                }
            }
            NodeAction::CopyPath(id) => {
                if let Some(ref tree) = self.tree {
                    let path = tree.full_path(id).to_string_lossy().into_owned();
                    ctx.copy_text(path);
                    self.set_status(strings.status_copied);
                }
            }
            NodeAction::RequestTrash(id) => {
                if !self.safe_mode {
                    self.pending_confirm = Some(PendingConfirm::Trash(id));
                }
            }
            NodeAction::RequestDelete(id) => {
                if !self.safe_mode {
                    self.pending_confirm = Some(PendingConfirm::Delete(id));
                }
            }
        }
    }

    fn poll_background_jobs(&mut self, ctx: &egui::Context) {
        if let Some(ref run) = self.running_scan {
            ctx.request_repaint_after(Duration::from_millis(60));
            if let Ok(result) = run.rx.try_recv() {
                self.running_scan = None;
                match result {
                    Ok(tree) => {
                        self.focus_root = 0;
                        self.history.clear();
                        self.selected = None;
                        self.expanded.clear();
                        if let Some(&first) = tree.node(0).children.first()
                            && tree.node(first).is_dir
                        {
                            self.expanded.insert(first);
                        }
                        self.tree = Some(tree);
                    }
                    Err(e) => self.set_status(e),
                }
            }
        }

        if let Some(ref rdup) = self.running_dup {
            ctx.request_repaint_after(Duration::from_millis(60));
            if let Ok(rep) = rdup.rx.try_recv() {
                self.running_dup = None;
                self.dup_report = Some(rep);
            }
        }
    }

    fn show_top_toolbar(&mut self, ui: &mut Ui, ctx: &egui::Context, palette: Palette) {
        let strings = self.language.strings();

        egui::Panel::top("top_toolbar")
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Brand mark
                    ui.label(
                        RichText::new("TreeLens")
                            .strong()
                            .size(17.0)
                            .color(palette.accent),
                    );
                    ui.separator();

                    // Drives Home
                    if ui
                        .selectable_label(
                            self.tree.is_none() && self.running_scan.is_none(),
                            strings.home_drives,
                        )
                        .clicked()
                    {
                        self.tree = None;
                        self.drives = discover_drives();
                    }

                    // Scan Folder native picker
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(strings.scan_folder)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.accent),
                        )
                        .clicked()
                        && let Some(folder) = rfd::FileDialog::new().pick_folder()
                    {
                        self.start_scan(folder);
                    }

                    if let Some(ref tree) = self.tree {
                        let root_p = tree.root_path.clone();
                        if ui.button(strings.rescan).clicked() {
                            self.start_scan(root_p);
                        }
                        if ui
                            .add_enabled(!self.history.is_empty(), egui::Button::new(strings.back))
                            .clicked()
                        {
                            self.go_back();
                        }
                        if ui
                            .add_enabled(self.focus_root != 0, egui::Button::new(strings.up_level))
                            .clicked()
                        {
                            self.go_up();
                        }

                        // Export menu
                        ui.menu_button(strings.export, |ui| {
                            self.show_export_menu(ui, strings);
                        });
                    }

                    if let Some(ref run) = self.running_scan
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(strings.cancel_scan).color(Color32::WHITE),
                                )
                                .fill(palette.danger),
                            )
                            .clicked()
                    {
                        run.progress.request_cancel();
                    }

                    // Right-aligned controls: Safe Mode, Logical/Alloc, Units, Theme, Language, Options, About
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(strings.about).clicked() {
                            self.show_about_modal = true;
                        }
                        if ui.button(strings.settings).clicked() {
                            self.show_options_modal = true;
                        }

                        // Language dropdown (8 languages live!)
                        egui::ComboBox::from_id_salt("lang_selector")
                            .width(96.0)
                            .selected_text(self.language.native_name())
                            .show_ui(ui, |ui| {
                                for lang in Language::ALL {
                                    ui.selectable_value(
                                        &mut self.language,
                                        lang,
                                        lang.native_name(),
                                    );
                                }
                            });

                        // Theme toggle
                        let theme_lbl = match self.theme {
                            AppTheme::Dark => strings.theme_light,
                            AppTheme::Light => strings.theme_dark,
                        };
                        if ui.button(theme_lbl).clicked() {
                            self.theme = match self.theme {
                                AppTheme::Dark => AppTheme::Light,
                                AppTheme::Light => AppTheme::Dark,
                            };
                            self.theme.apply(ctx);
                        }

                        // Binary / Decimal toggle
                        let unit_lbl = match self.size_unit {
                            SizeUnit::Binary => strings.unit_binary,
                            SizeUnit::Decimal => strings.unit_decimal,
                        };
                        if ui.button(unit_lbl).clicked() {
                            self.size_unit = match self.size_unit {
                                SizeUnit::Binary => SizeUnit::Decimal,
                                SizeUnit::Decimal => SizeUnit::Binary,
                            };
                        }

                        // Logical / Allocated toggle
                        let mode_lbl = match self.size_mode {
                            SizeMode::Logical => strings.size_logical,
                            SizeMode::Allocated => strings.size_allocated,
                        };
                        if ui.button(mode_lbl).clicked() {
                            self.size_mode = match self.size_mode {
                                SizeMode::Logical => SizeMode::Allocated,
                                SizeMode::Allocated => SizeMode::Logical,
                            };
                        }

                        // Safe Mode (Read-Only Protection) toggle pill
                        let safe_btn = if self.safe_mode {
                            egui::Button::new(
                                RichText::new(format!("[RO] {}", strings.safe_mode))
                                    .strong()
                                    .color(palette.safe_fg),
                            )
                            .fill(palette.safe_bg)
                        } else {
                            egui::Button::new(strings.safe_mode)
                        };
                        if ui
                            .add(safe_btn)
                            .on_hover_text(strings.safe_mode_tooltip)
                            .clicked()
                        {
                            self.safe_mode = !self.safe_mode;
                        }
                    });
                });
            });
    }

    fn show_export_menu(&mut self, ui: &mut Ui, strings: &Strings) {
        let Some(ref tree) = self.tree else {
            return;
        };
        let tree_clone = tree.clone();
        let focus = self.focus_root;
        let unit = self.size_unit;
        let mode = self.size_mode;

        if ui.button(strings.export_html).clicked() {
            ui.close();
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name("treelens-report.html")
                .add_filter("HTML", &["html"])
                .save_file()
            {
                match export_html(&tree_clone, focus, unit, mode, &dest) {
                    Ok(()) => {
                        self.set_status(format!("{} {}", strings.export_success, dest.display()))
                    }
                    Err(e) => self.set_status(e),
                }
            }
        }
        if ui.button(strings.export_json).clicked() {
            ui.close();
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name("treelens-snapshot.json")
                .add_filter("JSON", &["json"])
                .save_file()
            {
                match export_json(&tree_clone, focus, &dest) {
                    Ok(()) => {
                        self.set_status(format!("{} {}", strings.export_success, dest.display()))
                    }
                    Err(e) => self.set_status(e),
                }
            }
        }
        if ui.button(strings.export_csv).clicked() {
            ui.close();
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name("treelens-report.csv")
                .add_filter("CSV", &["csv"])
                .save_file()
            {
                match export_csv(&tree_clone, focus, &dest) {
                    Ok(()) => {
                        self.set_status(format!("{} {}", strings.export_success, dest.display()))
                    }
                    Err(e) => self.set_status(e),
                }
            }
        }
        if ui.button(strings.export_md).clicked() {
            ui.close();
            if let Some(dest) = rfd::FileDialog::new()
                .set_file_name("treelens-report.md")
                .add_filter("Markdown", &["md"])
                .save_file()
            {
                match export_markdown(&tree_clone, focus, unit, mode, &dest) {
                    Ok(()) => {
                        self.set_status(format!("{} {}", strings.export_success, dest.display()))
                    }
                    Err(e) => self.set_status(e),
                }
            }
        }
    }

    fn show_home_screen(&mut self, ui: &mut Ui, palette: Palette) {
        let strings = self.language.strings();
        let mut scan_target: Option<PathBuf> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 32.0).max(500.0));

                    ui.heading(
                        RichText::new(strings.drives_title)
                            .size(22.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.label(RichText::new(strings.drives_subtitle).color(palette.text_muted));
                    ui.add_space(14.0);

                    // Trust & Privacy Guarantee banner
                    egui::Frame::new()
                        .fill(palette.safe_bg)
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0, palette.accent))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(strings.trust_banner_title)
                                    .strong()
                                    .size(14.0)
                                    .color(palette.safe_fg),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(strings.trust_banner_body).color(palette.safe_fg),
                            );
                        });

                    ui.add_space(16.0);

                    // Custom path quick input
                    ui.horizontal(|ui| {
                        let resp = ui.add_sized(
                            [(ui.available_width() - 100.0).max(240.0), 30.0],
                            egui::TextEdit::singleline(&mut self.custom_path)
                                .hint_text(strings.custom_path_placeholder),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui
                            .add_sized(
                                [88.0, 30.0],
                                egui::Button::new(
                                    RichText::new(strings.scan_button)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(palette.accent),
                            )
                            .clicked()
                            || enter)
                            && !self.custom_path.trim().is_empty()
                        {
                            scan_target = Some(PathBuf::from(self.custom_path.trim()));
                        }
                    });

                    ui.add_space(14.0);

                    // Quick Locations strip
                    ui.label(
                        RichText::new(strings.quick_locations)
                            .strong()
                            .color(palette.text_muted),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        let quick_dirs = [
                            (strings.quick_home, dirs::home_dir()),
                            (strings.quick_downloads, dirs::download_dir()),
                            (strings.quick_documents, dirs::document_dir()),
                            (strings.quick_desktop, dirs::desktop_dir()),
                        ];
                        for (label, maybe_dir) in quick_dirs {
                            if let Some(dir) = maybe_dir
                                && dir.exists()
                                && ui
                                    .add(
                                        egui::Button::new(format!("{label}  ({})", dir.display()))
                                            .min_size(Vec2::new(0.0, 30.0)),
                                    )
                                    .clicked()
                            {
                                scan_target = Some(dir);
                            }
                        }
                    });

                    ui.add_space(18.0);

                    // Discovered Drives Cards
                    let drives_snapshot = self.drives.clone();
                    let card_w = (ui.available_width() - 36.0).clamp(360.0, 1140.0);
                    for d in &drives_snapshot {
                        egui::Frame::new()
                            .fill(palette.bg_card)
                            .corner_radius(CornerRadius::same(10))
                            .stroke(Stroke::new(1.0, palette.border))
                            .inner_margin(Margin::symmetric(16, 13))
                            .show(ui, |ui| {
                                ui.set_width(card_w);
                                ui.horizontal(|ui| {
                                    ui.strong(
                                        RichText::new(d.mount_point.to_string_lossy().as_ref())
                                            .size(16.0)
                                            .color(palette.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} • {}", d.fs_type, d.kind))
                                            .small()
                                            .color(palette.accent_secondary),
                                    );
                                    ui.label(
                                        RichText::new(format!("({})", d.name))
                                            .small()
                                            .color(palette.text_muted),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(strings.scan_button)
                                                            .strong()
                                                            .color(Color32::WHITE),
                                                    )
                                                    .fill(palette.accent),
                                                )
                                                .clicked()
                                            {
                                                scan_target = Some(d.mount_point.clone());
                                            }
                                        },
                                    );
                                });
                                ui.add_space(8.0);

                                // Capacity bar
                                let ratio = d.used_ratio();
                                let (br, _) = ui.allocate_exact_size(
                                    Vec2::new(card_w, 12.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .rect_filled(br, CornerRadius::same(6), palette.bg_app);
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(
                                        br.min,
                                        Vec2::new((br.width() * ratio).max(4.0), 12.0),
                                    ),
                                    CornerRadius::same(6),
                                    heat_bar_color(ratio),
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {} / {} {}  ({})",
                                            format_bytes(d.used_bytes, self.size_unit),
                                            strings.drive_used,
                                            format_bytes(d.total_bytes, self.size_unit),
                                            strings.drive_total,
                                            format_percent(d.used_bytes, d.total_bytes),
                                        ))
                                        .small(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} {}",
                                                    format_bytes(d.available_bytes, self.size_unit),
                                                    strings.drive_free
                                                ))
                                                .small()
                                                .strong()
                                                .color(palette.accent),
                                            );
                                        },
                                    );
                                });
                            });
                        ui.add_space(10.0);
                    }
                });
            });
        });

        if let Some(p) = scan_target {
            self.start_scan(p);
        }
    }

    fn show_scanning_screen(&mut self, ui: &mut Ui, palette: Palette) {
        let strings = self.language.strings();
        let Some(ref run) = self.running_scan else {
            return;
        };

        let files = run
            .progress
            .files_scanned
            .load(std::sync::atomic::Ordering::Relaxed);
        let dirs = run
            .progress
            .dirs_scanned
            .load(std::sync::atomic::Ordering::Relaxed);
        let bytes = run
            .progress
            .bytes_scanned
            .load(std::sync::atomic::Ordering::Relaxed);
        let skipped = run
            .progress
            .skipped_count
            .load(std::sync::atomic::Ordering::Relaxed);
        let cur = run.progress.snapshot_current_path();
        let elapsed_ms = run.started.elapsed().as_millis() as u64;

        ui.centered_and_justified(|ui| {
            egui::Frame::new()
                .fill(palette.bg_card)
                .corner_radius(CornerRadius::same(12))
                .stroke(Stroke::new(1.0, palette.border))
                .inner_margin(Margin::same(28))
                .show(ui, |ui| {
                    ui.set_max_width(540.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.add_space(10.0);
                        ui.heading(
                            RichText::new(strings.scanning_title).color(palette.text_primary),
                        );
                        ui.label(
                            RichText::new(run.target.to_string_lossy().as_ref())
                                .strong()
                                .color(palette.accent),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(format!("{}: {}", strings.files_label, format_count(files)));
                            ui.separator();
                            ui.label(format!("{}: {}", strings.folders_label, format_count(dirs)));
                            ui.separator();
                            ui.label(format!(
                                "{}: {}",
                                strings.scanned_label,
                                format_bytes(bytes, self.size_unit)
                            ));
                            ui.separator();
                            ui.label(format!(
                                "{}: {}",
                                strings.elapsed_label,
                                format_duration_ms(elapsed_ms)
                            ));
                        });
                        if skipped > 0 {
                            ui.label(
                                RichText::new(format!(
                                    "{}: {}",
                                    strings.skipped_label,
                                    format_count(skipped)
                                ))
                                .small()
                                .color(palette.warning),
                            );
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(cur)
                                .small()
                                .monospace()
                                .color(palette.text_muted),
                        );
                        ui.add_space(12.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(strings.cancel_scan).color(Color32::WHITE),
                                )
                                .fill(palette.danger),
                            )
                            .clicked()
                        {
                            run.progress.request_cancel();
                        }
                    });
                });
        });
    }

    fn show_scan_workspace(&mut self, ctx: &egui::Context, ui: &mut Ui, palette: Palette) {
        let strings = self.language.strings();
        let mut pending_action: Option<NodeAction> = None;
        let mut jump_to_ancestor: Option<NodeId> = None;

        // Breadcrumb bar + View Tabs
        egui::Frame::new()
            .fill(palette.bg_panel)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0, palette.border))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tree) = self.tree {
                        let chain = tree.ancestors(self.focus_root);
                        for (i, anc) in chain.iter().enumerate() {
                            if i > 0 {
                                ui.label(RichText::new("/").color(palette.text_muted));
                            }
                            let label = if *anc == 0 {
                                tree.root_path.to_string_lossy().into_owned()
                            } else {
                                tree.node(*anc).name.to_string()
                            };
                            let is_cur = *anc == self.focus_root;
                            let rt = if is_cur {
                                RichText::new(label).strong().color(palette.accent)
                            } else {
                                RichText::new(label).color(palette.text_primary)
                            };
                            if ui.selectable_label(is_cur, rt).clicked() && !is_cur {
                                jump_to_ancestor = Some(*anc);
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let fn_node = tree.node(self.focus_root);
                            ui.label(
                                RichText::new(format!(
                                    "{}  ({} {}, {} {})",
                                    format_bytes(fn_node.size(self.size_mode), self.size_unit),
                                    format_count(fn_node.file_count),
                                    strings.files_label.to_lowercase(),
                                    format_count(fn_node.dir_count),
                                    strings.folders_label.to_lowercase(),
                                ))
                                .monospace()
                                .strong()
                                .color(palette.text_primary),
                            );
                        });
                    }
                });
            });

        if let Some(anc) = jump_to_ancestor {
            self.zoom_to(anc);
        }

        ui.add_space(6.0);

        // Tabs bar + Search filter bar
        ui.horizontal(|ui| {
            let skipped_cnt = self.tree.as_ref().map(|t| t.skipped.len()).unwrap_or(0);
            let tabs = [
                (ActiveTab::SplitView, strings.tab_overview.to_string()),
                (ActiveTab::Treemap, strings.tab_treemap.to_string()),
                (ActiveTab::Sunburst, strings.tab_sunburst.to_string()),
                (ActiveTab::TopFiles, strings.tab_top_files.to_string()),
                (ActiveTab::Extensions, strings.tab_extensions.to_string()),
                (ActiveTab::FileAge, strings.tab_age.to_string()),
                (ActiveTab::Duplicates, strings.tab_duplicates.to_string()),
                (
                    ActiveTab::Skipped,
                    if skipped_cnt > 0 {
                        format!("{} ({skipped_cnt})", strings.tab_skipped)
                    } else {
                        strings.tab_skipped.to_string()
                    },
                ),
            ];
            for (tab, lbl) in tabs {
                let active = self.active_tab == tab;
                let btn = if active {
                    egui::Button::new(RichText::new(lbl).strong().color(Color32::WHITE))
                        .fill(palette.accent)
                } else {
                    egui::Button::new(lbl)
                };
                if ui.add(btn).clicked() {
                    self.active_tab = tab;
                }
            }

            // Live search filter on SplitView
            if self.active_tab == ActiveTab::SplitView {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.filter.is_active() && ui.small_button(strings.clear_filter).clicked() {
                        self.filter = SearchFilter::default();
                        self.min_size_text.clear();
                    }
                    let ms_resp = ui.add_sized(
                        [115.0, 22.0],
                        egui::TextEdit::singleline(&mut self.min_size_text)
                            .hint_text(strings.min_size_placeholder),
                    );
                    if ms_resp.changed() {
                        self.filter.min_size = parse_size_filter(&self.min_size_text);
                    }
                    ui.add_sized(
                        [180.0, 22.0],
                        egui::TextEdit::singleline(&mut self.filter.query)
                            .hint_text(strings.search_placeholder),
                    );
                    if let Some(ref ext) = self.filter.extension.clone()
                        && ui
                            .small_button(RichText::new(format!(".{ext} x")).color(palette.accent))
                            .clicked()
                    {
                        self.filter.extension = None;
                    }
                });
            }
        });

        ui.add_space(6.0);

        // Render active tab body
        match self.active_tab {
            ActiveTab::SplitView => {
                let avail = ui.available_size();
                let left_w = (avail.x * 0.56).max(340.0);
                let right_w = (avail.x - left_w - 10.0).max(240.0);

                ui.horizontal(|ui| {
                    // Left: Explorer Tree Table
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, avail.y),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            if let Some(ref tree) = self.tree
                                && let Some(act) = show_tree_view(
                                    ui,
                                    tree,
                                    self.focus_root,
                                    &mut self.expanded,
                                    self.selected,
                                    &mut self.sort_col,
                                    &mut self.sort_asc,
                                    &self.filter,
                                    self.size_mode,
                                    self.size_unit,
                                    self.safe_mode,
                                    palette,
                                    strings,
                                )
                            {
                                pending_action = Some(act);
                            }
                        },
                    );

                    // Right: Synchronized Squarified Treemap
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, avail.y),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut self.treemap_color_mode,
                                    TreemapColorMode::ByCategory,
                                    strings.treemap_color_category,
                                );
                                ui.selectable_value(
                                    &mut self.treemap_color_mode,
                                    TreemapColorMode::ByFolder,
                                    strings.treemap_color_depth,
                                );
                            });
                            ui.add_space(4.0);
                            if let Some(ref tree) = self.tree {
                                let res = show_treemap(
                                    ui,
                                    tree,
                                    self.focus_root,
                                    self.selected,
                                    self.size_mode,
                                    self.size_unit,
                                    self.treemap_color_mode,
                                    palette,
                                    strings,
                                );
                                if let Some(d) = res.double_clicked_dir {
                                    pending_action = Some(NodeAction::ZoomInto(d));
                                } else if let Some(c) = res.clicked {
                                    pending_action = Some(NodeAction::Select(c));
                                } else if let Some(r) = res.right_clicked {
                                    pending_action = Some(NodeAction::Reveal(r));
                                }
                            }
                        },
                    );
                });
            }
            ActiveTab::Treemap => {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.treemap_color_mode,
                        TreemapColorMode::ByCategory,
                        strings.treemap_color_category,
                    );
                    ui.selectable_value(
                        &mut self.treemap_color_mode,
                        TreemapColorMode::ByFolder,
                        strings.treemap_color_depth,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(strings.treemap_hint)
                                .small()
                                .color(palette.text_muted),
                        );
                    });
                });
                ui.add_space(4.0);
                if let Some(ref tree) = self.tree {
                    let res = show_treemap(
                        ui,
                        tree,
                        self.focus_root,
                        self.selected,
                        self.size_mode,
                        self.size_unit,
                        self.treemap_color_mode,
                        palette,
                        strings,
                    );
                    if let Some(d) = res.double_clicked_dir {
                        pending_action = Some(NodeAction::ZoomInto(d));
                    } else if let Some(c) = res.clicked {
                        pending_action = Some(NodeAction::Select(c));
                    }
                }
            }
            ActiveTab::Sunburst => {
                ui.label(
                    RichText::new(strings.sunburst_hint)
                        .small()
                        .color(palette.text_muted),
                );
                ui.add_space(4.0);
                if let Some(ref tree) = self.tree {
                    let res = show_sunburst(
                        ui,
                        tree,
                        self.focus_root,
                        self.selected,
                        self.size_mode,
                        self.size_unit,
                        palette,
                        strings,
                    );
                    if res.go_up {
                        self.go_up();
                    } else if let Some(d) = res.clicked_dir {
                        pending_action = Some(NodeAction::ZoomInto(d));
                    } else if let Some(f) = res.clicked_file {
                        pending_action = Some(NodeAction::Select(f));
                    }
                }
            }
            ActiveTab::TopFiles => {
                if let Some(ref tree) = self.tree {
                    pending_action = show_top_files(
                        ui,
                        tree,
                        self.focus_root,
                        self.size_mode,
                        self.size_unit,
                        self.safe_mode,
                        palette,
                        strings,
                    );
                }
            }
            ActiveTab::Extensions => {
                if let Some(ref tree) = self.tree
                    && let Some(ext) = show_extensions_view(
                        ui,
                        tree,
                        self.focus_root,
                        self.size_mode,
                        self.size_unit,
                        palette,
                        strings,
                    )
                {
                    self.filter.extension = Some(ext);
                    self.active_tab = ActiveTab::SplitView;
                }
            }
            ActiveTab::FileAge => {
                if let Some(ref tree) = self.tree {
                    show_age_view(
                        ui,
                        tree,
                        self.focus_root,
                        self.size_mode,
                        self.size_unit,
                        palette,
                        strings,
                    );
                }
            }
            ActiveTab::Duplicates => {
                let running_ref = self.running_dup.as_ref().map(|r| r.progress.as_ref());
                let (trigger, act) = show_duplicates_view(
                    ui,
                    &mut self.dup_min_size,
                    self.dup_report.as_ref(),
                    running_ref,
                    self.size_unit,
                    self.safe_mode,
                    palette,
                    strings,
                );
                if trigger {
                    self.start_dup_scan();
                }
                if act.is_some() {
                    pending_action = act;
                }
            }
            ActiveTab::Skipped => {
                if let Some(ref tree) = self.tree {
                    show_skipped_view(ui, tree, palette, strings);
                }
            }
        }

        if let Some(act) = pending_action {
            self.handle_node_action(act, ctx);
        }
    }

    fn show_bottom_status(&mut self, ui: &mut Ui, palette: Palette) {
        let strings = self.language.strings();

        egui::Panel::bottom("bottom_status")
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(Margin::symmetric(12, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tree) = self.tree {
                        ui.label(
                            RichText::new(format!(
                                "{} {}  •  {} {}  •  {}",
                                format_count(tree.stats.total_files),
                                strings.files_label.to_lowercase(),
                                format_count(tree.stats.total_dirs),
                                strings.folders_label.to_lowercase(),
                                format_duration_ms(tree.stats.duration_ms),
                            ))
                            .small()
                            .color(palette.text_muted),
                        );

                        if tree.stats.hardlink_dedup_count > 0 {
                            ui.separator();
                            ui.label(
                                RichText::new(format!(
                                    "{} {} ({})",
                                    format_count(tree.stats.hardlink_dedup_count),
                                    strings.hardlink_saved,
                                    format_bytes(tree.stats.hardlink_saved_bytes, self.size_unit)
                                ))
                                .small()
                                .color(palette.accent_secondary),
                            );
                        }

                        if tree.stats.permission_denied_count > 0 {
                            ui.separator();
                            if ui
                                .link(
                                    RichText::new(format!(
                                        "{} {}",
                                        format_count(tree.stats.permission_denied_count),
                                        strings.restricted_badge
                                    ))
                                    .small()
                                    .color(palette.warning),
                                )
                                .clicked()
                            {
                                self.active_tab = ActiveTab::Skipped;
                            }
                        }

                        if let Some(sel) = self.selected {
                            let sn = tree.node(sel);
                            ui.separator();
                            ui.label(
                                RichText::new(format!(
                                    "{} — {} ({})",
                                    sn.name,
                                    format_bytes(sn.size(self.size_mode), self.size_unit),
                                    format_percent(
                                        sn.size(self.size_mode),
                                        tree.node(self.focus_root).size(self.size_mode)
                                    )
                                ))
                                .small()
                                .color(palette.accent),
                            );
                        }
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "TreeLens v{}  •  {}  •  GPL-3.0",
                                env!("CARGO_PKG_VERSION"),
                                strings.status_ready
                            ))
                            .small()
                            .color(palette.text_muted),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((ref msg, ts)) = self.status_message
                            && ts.elapsed() < Duration::from_secs(6)
                        {
                            ui.label(RichText::new(msg).small().color(palette.accent));
                        }
                    });
                });
            });
    }

    fn show_modals(&mut self, ctx: &egui::Context, palette: Palette) {
        let strings = self.language.strings();

        // Trash / Permanent Delete confirmation dialog
        if let Some(confirm) = self.pending_confirm.clone() {
            let (nid, is_perm, title, body, btn_col) = match confirm {
                PendingConfirm::Trash(id) => (
                    id,
                    false,
                    strings.confirm_trash_title,
                    strings.confirm_trash_body,
                    palette.warning,
                ),
                PendingConfirm::Delete(id) => (
                    id,
                    true,
                    strings.confirm_delete_title,
                    strings.confirm_delete_body,
                    palette.danger,
                ),
            };

            let (path_str, size_str) = if let Some(ref tree) = self.tree {
                (
                    tree.full_path(nid).to_string_lossy().into_owned(),
                    format_bytes(tree.node(nid).size(self.size_mode), self.size_unit),
                )
            } else {
                (String::new(), String::new())
            };

            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_max_width(480.0);
                    ui.label(body);
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(palette.bg_card)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&path_str).monospace().strong());
                            ui.label(
                                RichText::new(format!("{}: {size_str}", strings.col_size))
                                    .color(btn_col),
                            );
                        });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button(strings.confirm_cancel).clicked() {
                            self.pending_confirm = None;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(strings.confirm_proceed)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(btn_col),
                            )
                            .clicked()
                        {
                            self.pending_confirm = None;
                            if let Some(ref mut tree) = self.tree {
                                let path = tree.full_path(nid);
                                let res = if is_perm {
                                    delete_permanently(&path)
                                } else {
                                    move_to_trash(&path)
                                };
                                match res {
                                    Ok(()) => {
                                        tree.mark_removed(nid);
                                        if self.selected == Some(nid) {
                                            self.selected = None;
                                        }
                                        self.set_status(if is_perm {
                                            strings.status_deleted
                                        } else {
                                            strings.status_trashed
                                        });
                                    }
                                    Err(e) => self.set_status(e),
                                }
                            }
                        }
                    });
                });
        }

        // Scan Options modal
        if self.show_options_modal {
            egui::Window::new(strings.settings)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(380.0);
                    ui.checkbox(&mut self.scan_config.same_filesystem, strings.opt_same_fs);
                    ui.checkbox(
                        &mut self.scan_config.skip_virtual_fs,
                        strings.opt_skip_virtual,
                    );
                    ui.checkbox(
                        &mut self.scan_config.deduplicate_hardlinks,
                        strings.opt_dedup_hardlinks,
                    );
                    ui.checkbox(
                        &mut self.scan_config.include_hidden,
                        strings.opt_include_hidden,
                    );
                    ui.checkbox(
                        &mut self.scan_config.follow_symlinks,
                        strings.opt_follow_symlinks,
                    );
                    ui.add_space(10.0);
                    if ui.button("OK").clicked() {
                        self.show_options_modal = false;
                    }
                });
        }

        // About modal
        if self.show_about_modal {
            egui::Window::new(format!("{} TreeLens", strings.about))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_max_width(440.0);
                    ui.heading(
                        RichText::new(format!("TreeLens v{}", env!("CARGO_PKG_VERSION")))
                            .color(palette.accent),
                    );
                    ui.label(RichText::new(strings.app_tagline).color(palette.text_muted));
                    ui.add_space(8.0);
                    ui.label(strings.about_body);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("License: GNU General Public License v3.0 (GPL-3.0-only)")
                            .small()
                            .monospace(),
                    );
                    ui.add_space(10.0);
                    if ui.button("OK").clicked() {
                        self.show_about_modal = false;
                    }
                });
        }
    }

    /// Automated screenshot & animation frame capture driver (only active when `--demo-capture` is passed).
    fn tick_demo_capture(&mut self, ctx: &egui::Context) {
        let Some(ref mut demo) = self.demo else {
            return;
        };

        if let Some(ref flag) = demo.pending_save {
            if flag.load(std::sync::atomic::Ordering::Acquire) {
                demo.pending_save = None;
                demo.stage += 1;
                demo.wait_frames = 4;
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
            return;
        }

        // Wait for async scan or duplicate scan to complete before advancing
        if self.running_scan.is_some() || self.running_dup.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }

        if demo.wait_frames > 0 {
            demo.wait_frames -= 1;
            ctx.request_repaint();
            return;
        }

        let trigger_capture = |demo: &mut DemoRunner, ctx: &egui::Context, fname: &str| {
            let out_path = demo.output_dir.join(fname);
            let done_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let done_cb = done_flag.clone();
            let ctx_cb = ctx.clone();
            demo.pending_save = Some(done_flag);
            ctx.request_screenshot(move |image| {
                let size = image.resolution();
                let mut rgba = Vec::with_capacity(size[0] * size[1] * 4);
                for p in image.pixels() {
                    rgba.extend_from_slice(&p.to_array());
                }
                if let Some(buf) = image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, rgba)
                {
                    let _ = buf.save(&out_path);
                }
                done_cb.store(true, std::sync::atomic::Ordering::Release);
                ctx_cb.request_repaint();
            });
        };

        let stage = demo.stage;
        let scan_p = demo.demo_scan_path.clone();

        match stage {
            // 0: Drives Home screenshot (Dark English)
            0 => {
                self.language = Language::En;
                self.theme = AppTheme::Dark;
                self.theme.apply(ctx);
                trigger_capture(demo, ctx, "screenshot-drives-home.png");
            }
            // 1: Trigger scan of demo workspace
            1 => {
                demo.stage += 1;
                demo.wait_frames = 5;
                self.start_scan(scan_p);
            }
            // 2: Split View (Tree + Squarified Treemap, Dark English)
            2 => {
                self.active_tab = ActiveTab::SplitView;
                self.treemap_color_mode = TreemapColorMode::ByCategory;
                if let Some(ref tree) = self.tree
                    && let Some(&first) = tree.node(0).children.first()
                {
                    self.expanded.insert(first);
                    self.selected = Some(first);
                }
                demo.stage += 1;
                demo.wait_frames = 3;
            }
            3 => {
                trigger_capture(demo, ctx, "screenshot-dark-treemap.png");
            }
            // 4: Full Treemap view
            4 => {
                self.active_tab = ActiveTab::Treemap;
                demo.stage += 1;
                demo.wait_frames = 3;
            }
            5 => {
                trigger_capture(demo, ctx, "frame-treemap.png");
            }
            // 6: Sunburst Rings view
            6 => {
                self.active_tab = ActiveTab::Sunburst;
                demo.stage += 1;
                demo.wait_frames = 3;
            }
            7 => {
                trigger_capture(demo, ctx, "screenshot-sunburst.png");
            }
            // 8: Top 100 Files view
            8 => {
                self.active_tab = ActiveTab::TopFiles;
                demo.stage += 1;
                demo.wait_frames = 3;
            }
            9 => {
                trigger_capture(demo, ctx, "screenshot-top-files.png");
            }
            // 10: Extensions & Categories view
            10 => {
                self.active_tab = ActiveTab::Extensions;
                demo.stage += 1;
                demo.wait_frames = 3;
            }
            11 => {
                trigger_capture(demo, ctx, "screenshot-extensions.png");
            }
            // 12: File Age Distribution view
            12 => {
                self.active_tab = ActiveTab::FileAge;
                demo.stage += 1;
                demo.wait_frames = 3;
            }
            13 => {
                trigger_capture(demo, ctx, "frame-age.png");
            }
            // 14: Trigger BLAKE3 Duplicate scan
            14 => {
                self.active_tab = ActiveTab::Duplicates;
                self.dup_min_size = "10KB".to_string();
                demo.stage += 1;
                demo.wait_frames = 4;
                self.start_dup_scan();
            }
            // 15: Capture Duplicates view
            15 => {
                trigger_capture(demo, ctx, "screenshot-duplicates.png");
            }
            // 16: Switch to Light Theme + Italiano + Safe Mode + Split View!
            16 => {
                self.language = Language::It;
                self.theme = AppTheme::Light;
                self.theme.apply(ctx);
                self.safe_mode = true;
                self.active_tab = ActiveTab::SplitView;
                demo.stage += 1;
                demo.wait_frames = 4;
            }
            17 => {
                trigger_capture(demo, ctx, "screenshot-light-italian.png");
            }
            // 18: Done — exit cleanly
            _ => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        ctx.request_repaint();
    }
}

impl eframe::App for TreeLensApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.theme_applied {
            self.theme.apply(&ctx);
            self.theme_applied = true;
        }

        self.poll_background_jobs(&ctx);

        // Keyboard shortcuts: Escape = clear modal/selection
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.pending_confirm = None;
            self.show_options_modal = false;
            self.show_about_modal = false;
        }

        let palette = self.theme.palette();
        self.show_top_toolbar(ui, &ctx, palette);
        self.show_bottom_status(ui, palette);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_app)
                    .inner_margin(Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                if self.running_scan.is_some() {
                    self.show_scanning_screen(ui, palette);
                } else if self.tree.is_some() {
                    self.show_scan_workspace(&ctx, ui, palette);
                } else {
                    self.show_home_screen(ui, palette);
                }
            });

        self.show_modals(&ctx, palette);
        self.tick_demo_capture(&ctx);
    }
}

/// Launch the native cross-platform TreeLens desktop GUI.
pub fn run_gui(
    initial_path: Option<PathBuf>,
    language: Language,
    demo_cfg: Option<DemoCaptureConfig>,
) -> Result<(), String> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TreeLens — Open-Source Disk Space Analyzer")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([860.0, 560.0]);

    if let Some(icon) = icon::load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "TreeLens",
        options,
        Box::new(move |_cc| Ok(Box::new(TreeLensApp::new(initial_path, language, demo_cfg)))),
    )
    .map_err(|e| format!("Failed to launch GUI: {e}"))
}
