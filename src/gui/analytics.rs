use chrono::Utc;
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, Ui, Vec2};

use crate::core::duplicates::{DupProgress, DuplicateReport};
use crate::core::format::{
    SizeMode, SizeUnit, format_bytes, format_count, format_duration_ms, format_percent,
    format_timestamp,
};
use crate::core::model::{NodeId, ScanTree, SkipReason};
use crate::gui::theme::{Palette, category_color, heat_bar_color};
use crate::gui::tree_view::NodeAction;
use crate::i18n::Strings;

/// Top 100 Largest Files view (TreeSize Pro feature).
#[allow(clippy::too_many_arguments)]
pub fn show_top_files(
    ui: &mut Ui,
    tree: &ScanTree,
    focus_root: NodeId,
    size_mode: SizeMode,
    size_unit: SizeUnit,
    safe_mode: bool,
    palette: Palette,
    strings: &Strings,
) -> Option<NodeAction> {
    let mut action = None;
    let total = tree.node(focus_root).size(size_mode).max(1);
    let top = tree.top_files(focus_root, size_mode, 100);

    ui.horizontal(|ui| {
        ui.heading(RichText::new(strings.top_files_title).color(palette.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    top.len(),
                    strings.files_label.to_lowercase()
                ))
                .color(palette.text_muted),
            );
        });
    });
    ui.add_space(6.0);

    ScrollArea::vertical()
        .id_salt("top_files_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (rank, fid) in top.into_iter().enumerate() {
                let node = tree.node(fid);
                let cat = tree.extensions.category(node.ext_id);
                let sz = node.size(size_mode);
                let ratio = (sz as f32 / total as f32).clamp(0.0, 1.0);
                let full_path = tree.full_path(fid);

                egui::Frame::new()
                    .fill(if rank % 2 == 0 {
                        palette.bg_card
                    } else {
                        palette.bg_panel
                    })
                    .corner_radius(CornerRadius::same(6))
                    .stroke(Stroke::new(0.6, palette.border))
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("#{:02}", rank + 1))
                                    .monospace()
                                    .strong()
                                    .color(palette.accent),
                            );
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 4.5, category_color(cat));

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(node.name.as_ref());
                                    let ext = tree.extensions.get(node.ext_id);
                                    if !ext.is_empty() {
                                        ui.label(
                                            RichText::new(format!(".{ext}"))
                                                .small()
                                                .monospace()
                                                .color(category_color(cat)),
                                        );
                                    }
                                });
                                ui.label(
                                    RichText::new(full_path.to_string_lossy().as_ref())
                                        .small()
                                        .color(palette.text_muted),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if !safe_mode
                                        && ui
                                            .small_button(
                                                RichText::new(strings.action_trash)
                                                    .color(palette.warning),
                                            )
                                            .clicked()
                                    {
                                        action = Some(NodeAction::RequestTrash(fid));
                                    }
                                    if ui.small_button(strings.action_reveal).clicked() {
                                        action = Some(NodeAction::Reveal(fid));
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format_timestamp(node.modified))
                                            .small()
                                            .monospace()
                                            .color(palette.text_muted),
                                    );
                                    ui.add_space(6.0);

                                    // Compact proportional share pill
                                    let (bar_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(72.0, 14.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        bar_rect,
                                        CornerRadius::same(3),
                                        palette.bg_app,
                                    );
                                    let fw = (bar_rect.width() * ratio).max(3.0);
                                    ui.painter().rect_filled(
                                        egui::Rect::from_min_size(
                                            bar_rect.min,
                                            Vec2::new(fw, 14.0),
                                        ),
                                        CornerRadius::same(3),
                                        heat_bar_color(ratio),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format_bytes(sz, size_unit))
                                            .monospace()
                                            .strong()
                                            .color(palette.text_primary),
                                    );
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
        });

    action
}

/// File Extensions & Semantic Categories breakdown view.
/// Returns `Some(ext)` if the user clicks an extension to filter the tree by it.
#[allow(clippy::too_many_arguments)]
pub fn show_extensions_view(
    ui: &mut Ui,
    tree: &ScanTree,
    focus_root: NodeId,
    size_mode: SizeMode,
    size_unit: SizeUnit,
    palette: Palette,
    strings: &Strings,
) -> Option<String> {
    let mut clicked_ext: Option<String> = None;
    let total = tree.node(focus_root).size(size_mode).max(1);
    let cats = tree.category_breakdown(focus_root, size_mode);
    let exts = tree.extension_breakdown(focus_root, size_mode);

    ui.heading(RichText::new(strings.categories_title).color(palette.text_primary));
    ui.add_space(6.0);

    // Stacked horizontal category bar
    let bar_w = ui.available_width();
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 26.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(6), palette.bg_card);
    let mut cur_x = bar_rect.min.x;
    for c in &cats {
        let sz = match size_mode {
            SizeMode::Logical => c.logical_size,
            SizeMode::Allocated => c.allocated_size,
        };
        let w = (sz as f64 / total as f64) as f32 * bar_rect.width();
        if w >= 1.5 {
            let seg = egui::Rect::from_min_size(
                egui::Pos2::new(cur_x, bar_rect.min.y),
                Vec2::new(w, bar_rect.height()),
            );
            ui.painter()
                .rect_filled(seg, CornerRadius::same(2), category_color(c.category));
            cur_x += w;
        }
    }

    ui.add_space(8.0);

    // Category legend cards wrapped cleanly
    ui.horizontal_wrapped(|ui| {
        for c in &cats {
            let sz = match size_mode {
                SizeMode::Logical => c.logical_size,
                SizeMode::Allocated => c.allocated_size,
            };
            egui::Frame::new()
                .fill(palette.bg_card)
                .corner_radius(CornerRadius::same(6))
                .stroke(Stroke::new(1.0, palette.border))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (dr, _) =
                            ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(dr.center(), 4.5, category_color(c.category));
                        ui.strong(strings.category_name(c.category));
                        ui.label(
                            RichText::new(format!(
                                "{} ({}) • {} {}",
                                format_bytes(sz, size_unit),
                                format_percent(sz, total),
                                format_count(c.file_count),
                                strings.files_label.to_lowercase()
                            ))
                            .small()
                            .color(palette.text_muted),
                        );
                    });
                });
        }
    });

    ui.add_space(14.0);
    ui.heading(RichText::new(strings.extensions_title).color(palette.text_primary));
    ui.add_space(6.0);

    ScrollArea::vertical()
        .id_salt("ext_breakdown_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let full_w = ui.available_width();
            let bar_len = (full_w - 520.0).clamp(120.0, 520.0);
            for (idx, e) in exts.iter().take(150).enumerate() {
                let sz = match size_mode {
                    SizeMode::Logical => e.logical_size,
                    SizeMode::Allocated => e.allocated_size,
                };
                let ratio = (sz as f32 / total as f32).clamp(0.0, 1.0);
                egui::Frame::new()
                    .fill(if idx % 2 == 0 {
                        palette.bg_card
                    } else {
                        palette.bg_panel
                    })
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width((full_w - 22.0).max(400.0));
                        ui.horizontal(|ui| {
                            let col = category_color(e.category);
                            if ui
                                .add_sized(
                                    [86.0, 20.0],
                                    egui::Button::new(
                                        RichText::new(&e.ext).monospace().strong().color(col),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                                && e.ext.starts_with('.')
                            {
                                clicked_ext = Some(e.ext.trim_start_matches('.').to_string());
                            }
                            ui.add_sized(
                                [132.0, 18.0],
                                egui::Label::new(
                                    RichText::new(strings.category_name(e.category))
                                        .small()
                                        .color(palette.text_muted),
                                ),
                            );

                            let (br, _) = ui.allocate_exact_size(
                                Vec2::new(bar_len, 14.0),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(br, CornerRadius::same(4), palette.bg_app);
                            let fw = (br.width() * ratio).max(if sz > 0 { 4.0 } else { 0.0 });
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(br.min, Vec2::new(fw, 14.0)),
                                CornerRadius::same(4),
                                col,
                            );

                            ui.add_space(12.0);
                            ui.add_sized(
                                [92.0, 18.0],
                                egui::Label::new(
                                    RichText::new(format_bytes(sz, size_unit))
                                        .monospace()
                                        .strong(),
                                ),
                            );
                            ui.add_sized(
                                [56.0, 18.0],
                                egui::Label::new(
                                    RichText::new(format_percent(sz, total))
                                        .monospace()
                                        .color(palette.text_muted),
                                ),
                            );
                            ui.add_sized(
                                [82.0, 18.0],
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        format_count(e.file_count),
                                        strings.files_label.to_lowercase()
                                    ))
                                    .small()
                                    .color(palette.text_muted),
                                ),
                            );
                        });
                    });
                ui.add_space(2.0);
            }
        });

    clicked_ext
}

/// File Age Distribution bar chart view.
pub fn show_age_view(
    ui: &mut Ui,
    tree: &ScanTree,
    focus_root: NodeId,
    size_mode: SizeMode,
    size_unit: SizeUnit,
    palette: Palette,
    strings: &Strings,
) {
    let now = Utc::now().timestamp();
    let buckets = tree.age_distribution(focus_root, now);
    let max_sz = buckets
        .iter()
        .map(|b| match size_mode {
            SizeMode::Logical => b.logical_size,
            SizeMode::Allocated => b.allocated_size,
        })
        .max()
        .unwrap_or(1)
        .max(1);
    let total_sz: u64 = buckets
        .iter()
        .map(|b| match size_mode {
            SizeMode::Logical => b.logical_size,
            SizeMode::Allocated => b.allocated_size,
        })
        .sum::<u64>()
        .max(1);

    ui.heading(RichText::new(strings.age_title).color(palette.text_primary));
    ui.add_space(10.0);

    let bucket_colors = [
        Color32::from_rgb(16, 185, 129),
        Color32::from_rgb(6, 182, 212),
        Color32::from_rgb(56, 189, 248),
        Color32::from_rgb(139, 92, 246),
        Color32::from_rgb(245, 158, 11),
        Color32::from_rgb(239, 68, 68),
    ];

    for b in &buckets {
        let sz = match size_mode {
            SizeMode::Logical => b.logical_size,
            SizeMode::Allocated => b.allocated_size,
        };
        let ratio = (sz as f32 / max_sz as f32).clamp(0.0, 1.0);
        let col = bucket_colors[b.bucket_index % bucket_colors.len()];

        egui::Frame::new()
            .fill(palette.bg_card)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0, palette.border))
            .inner_margin(egui::Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [130.0, 22.0],
                        egui::Label::new(
                            RichText::new(strings.age_buckets[b.bucket_index])
                                .strong()
                                .color(palette.text_primary),
                        ),
                    );
                    let bar_w = (ui.available_width() - 250.0).max(100.0);
                    let (br, _) =
                        ui.allocate_exact_size(Vec2::new(bar_w, 22.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(br, CornerRadius::same(5), palette.bg_app);
                    let fw = (br.width() * ratio).max(if sz > 0 { 4.0 } else { 0.0 });
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(br.min, Vec2::new(fw, 22.0)),
                        CornerRadius::same(5),
                        col,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} {} ({})",
                                format_count(b.file_count),
                                strings.files_label.to_lowercase(),
                                format_percent(sz, total_sz)
                            ))
                            .small()
                            .color(palette.text_muted),
                        );
                        ui.add_space(10.0);
                        ui.strong(RichText::new(format_bytes(sz, size_unit)).monospace());
                    });
                });
            });
        ui.add_space(6.0);
    }
}

/// Exact BLAKE3 Duplicate Files panel.
#[allow(clippy::too_many_arguments)]
pub fn show_duplicates_view(
    ui: &mut Ui,
    min_size_input: &mut String,
    report: Option<&DuplicateReport>,
    running: Option<&DupProgress>,
    size_unit: SizeUnit,
    safe_mode: bool,
    palette: Palette,
    strings: &Strings,
) -> (bool, Option<NodeAction>) {
    let mut trigger_scan = false;
    let mut action = None;

    ui.heading(RichText::new(strings.dup_title).color(palette.text_primary));
    ui.label(RichText::new(strings.dup_subtitle).color(palette.text_muted));
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        ui.label(strings.dup_min_size);
        ui.add_sized([110.0, 26.0], egui::TextEdit::singleline(min_size_input));
        if running.is_some() {
            ui.spinner();
            if let Some(p) = running {
                let c = p.candidates.load(std::sync::atomic::Ordering::Relaxed);
                let h = p.hashed.load(std::sync::atomic::Ordering::Relaxed);
                ui.label(format!("{} ({h} / {c})", strings.dup_scanning));
            }
        } else if ui
            .add(
                egui::Button::new(
                    RichText::new(strings.dup_scan_btn)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(palette.accent),
            )
            .clicked()
        {
            trigger_scan = true;
        }
    });

    ui.add_space(10.0);

    if let Some(rep) = report {
        // Summary KPI strip
        ui.horizontal(|ui| {
            kpi_chip(
                ui,
                strings.dup_reclaimable,
                &format_bytes(rep.total_reclaimable_bytes, size_unit),
                palette.warning,
                palette,
            );
            kpi_chip(
                ui,
                strings.dup_groups,
                &format_count(rep.groups.len() as u64),
                palette.accent,
                palette,
            );
            kpi_chip(
                ui,
                strings.elapsed_label,
                &format_duration_ms(rep.duration_ms),
                palette.accent_secondary,
                palette,
            );
        });
        ui.add_space(10.0);

        if rep.groups.is_empty() {
            ui.label(RichText::new(strings.dup_none_found).color(palette.text_muted));
        } else {
            ScrollArea::vertical()
                .id_salt("dup_groups_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (idx, g) in rep.groups.iter().take(120).enumerate() {
                        egui::Frame::new()
                            .fill(palette.bg_card)
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.0, palette.border))
                            .inner_margin(egui::Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(format!(
                                        "#{}  •  {} × {} {}",
                                        idx + 1,
                                        format_bytes(g.file_size, size_unit),
                                        g.files.len(),
                                        strings.dup_copies
                                    ));
                                    ui.label(
                                        RichText::new(format!(
                                            "({}: {})",
                                            strings.dup_reclaimable,
                                            format_bytes(g.reclaimable_bytes, size_unit)
                                        ))
                                        .color(palette.warning),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("BLAKE3: {}", &g.hash[..16]))
                                                    .small()
                                                    .monospace()
                                                    .color(palette.text_muted),
                                            );
                                        },
                                    );
                                });
                                ui.separator();
                                for (fi, (nid, path)) in g.files.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        let badge = if fi == 0 { "[keep]" } else { "[dup] " };
                                        let bcol = if fi == 0 {
                                            palette.accent
                                        } else {
                                            palette.warning
                                        };
                                        ui.label(
                                            RichText::new(badge).monospace().small().color(bcol),
                                        );
                                        ui.label(path.to_string_lossy().as_ref());
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if !safe_mode
                                                    && ui
                                                        .small_button(
                                                            RichText::new(strings.action_trash)
                                                                .color(palette.warning),
                                                        )
                                                        .clicked()
                                                {
                                                    action = Some(NodeAction::RequestTrash(*nid));
                                                }
                                                if ui.small_button(strings.action_reveal).clicked()
                                                {
                                                    action = Some(NodeAction::Reveal(*nid));
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                        ui.add_space(6.0);
                    }
                });
        }
    }

    (trigger_scan, action)
}

/// Transparent inspector of skipped / access-restricted paths.
pub fn show_skipped_view(ui: &mut Ui, tree: &ScanTree, palette: Palette, strings: &Strings) {
    ui.heading(RichText::new(strings.skipped_title).color(palette.text_primary));
    ui.label(RichText::new(strings.skipped_subtitle).color(palette.text_muted));
    ui.add_space(10.0);

    if tree.skipped.is_empty() {
        egui::Frame::new()
            .fill(palette.safe_bg)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(strings.skipped_none)
                        .strong()
                        .color(palette.safe_fg),
                );
            });
        return;
    }

    ScrollArea::vertical()
        .id_salt("skipped_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (i, entry) in tree.skipped.iter().enumerate() {
                let (reason_lbl, col) = match entry.reason {
                    SkipReason::PermissionDenied => (strings.reason_permission, palette.warning),
                    SkipReason::VirtualFilesystem => {
                        (strings.reason_virtual_fs, palette.accent_secondary)
                    }
                    SkipReason::CrossFilesystem => (strings.reason_cross_fs, palette.accent),
                    SkipReason::IoError => (strings.reason_io_error, palette.danger),
                };
                egui::Frame::new()
                    .fill(if i % 2 == 0 {
                        palette.bg_card
                    } else {
                        palette.bg_panel
                    })
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(reason_lbl).strong().small().color(col));
                            ui.label(entry.path.to_string_lossy().as_ref());
                        });
                    });
                ui.add_space(2.0);
            }
        });
}

fn kpi_chip(ui: &mut Ui, label: &str, value: &str, color: Color32, palette: Palette) {
    egui::Frame::new()
        .fill(palette.bg_card)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).small().color(palette.text_muted));
                ui.label(RichText::new(value).strong().size(15.0).color(color));
            });
        });
}
