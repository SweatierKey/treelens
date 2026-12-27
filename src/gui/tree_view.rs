use std::collections::HashSet;

use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2,
};

use crate::core::format::{
    SizeMode, SizeUnit, format_bytes, format_count, format_percent, format_timestamp,
};
use crate::core::model::{NodeId, ScanTree, SearchFilter, SortColumn};
use crate::gui::theme::{Palette, category_color, heat_bar_color};
use crate::i18n::Strings;

/// User action triggered from the Tree View or context menus.
#[derive(Debug, Clone)]
pub enum NodeAction {
    Select(NodeId),
    ZoomInto(NodeId),
    Reveal(NodeId),
    Open(NodeId),
    CopyPath(NodeId),
    RequestTrash(NodeId),
    RequestDelete(NodeId),
}

struct VisibleRow {
    node_id: NodeId,
    depth: usize,
    parent_total: u64,
}

/// TreeSize-style sortable hierarchical table with inline heat bars and virtualized scrolling.
#[allow(clippy::too_many_arguments)]
pub fn show_tree_view(
    ui: &mut Ui,
    tree: &ScanTree,
    focus_root: NodeId,
    expanded: &mut HashSet<NodeId>,
    selected: Option<NodeId>,
    sort_col: &mut SortColumn,
    sort_asc: &mut bool,
    filter: &SearchFilter,
    size_mode: SizeMode,
    size_unit: SizeUnit,
    safe_mode: bool,
    palette: Palette,
    strings: &Strings,
) -> Option<NodeAction> {
    let mut action: Option<NodeAction> = None;

    // Build flattened visible rows list (filtered flat list if filter active, else expandable tree)
    let mut rows: Vec<VisibleRow> = Vec::new();
    let root_total = tree.node(focus_root).size(size_mode).max(1);

    if filter.is_active() {
        let matches = tree.search(focus_root, filter, size_mode, 2000);
        for nid in matches {
            rows.push(VisibleRow {
                node_id: nid,
                depth: 0,
                parent_total: root_total,
            });
        }
    } else {
        collect_tree_rows(
            tree, focus_root, 0, expanded, *sort_col, *sort_asc, size_mode, &mut rows,
        );
    }

    let avail_w = ui.available_width();
    let col_size_w = 88.0;
    let col_alloc_w = 88.0;
    let col_bar_w = 112.0;
    let col_files_w = 66.0;
    let col_mod_w = 112.0;
    let compact = avail_w < 680.0;
    let fixed_w = if compact {
        col_size_w + col_bar_w + col_files_w + 18.0
    } else {
        col_size_w + col_alloc_w + col_bar_w + col_files_w + col_mod_w + 26.0
    };
    let col_name_w = (avail_w - fixed_w).max(170.0);

    // Sticky sortable header row
    egui::Frame::new()
        .fill(palette.bg_card)
        .corner_radius(CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        })
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                header_button(
                    ui,
                    strings.col_name,
                    SortColumn::Name,
                    sort_col,
                    sort_asc,
                    col_name_w,
                );
                header_button(
                    ui,
                    strings.col_size,
                    SortColumn::Size,
                    sort_col,
                    sort_asc,
                    col_size_w,
                );
                if !compact {
                    header_button(
                        ui,
                        strings.col_allocated,
                        SortColumn::Allocated,
                        sort_col,
                        sort_asc,
                        col_alloc_w,
                    );
                }
                header_button(
                    ui,
                    strings.col_percent,
                    SortColumn::Percent,
                    sort_col,
                    sort_asc,
                    col_bar_w,
                );
                header_button(
                    ui,
                    strings.col_files,
                    SortColumn::Files,
                    sort_col,
                    sort_asc,
                    col_files_w,
                );
                if !compact {
                    header_button(
                        ui,
                        strings.col_modified,
                        SortColumn::Modified,
                        sort_col,
                        sort_asc,
                        col_mod_w,
                    );
                }
            });
        });

    let row_height = 25.0;
    let total_rows = rows.len();

    if filter.is_active() {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    strings.filter_matches,
                    format_count(total_rows as u64)
                ))
                .small()
                .color(palette.accent),
            );
        });
    }

    ScrollArea::vertical()
        .id_salt("treelens_tree_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, total_rows, |ui, row_range| {
            for idx in row_range {
                let vr = &rows[idx];
                let node = tree.node(vr.node_id);
                let is_selected = selected == Some(vr.node_id);

                let (row_rect, row_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), row_height),
                    Sense::click(),
                );

                // Row zebra / selection / hover background
                let bg = if is_selected {
                    palette.bg_row_selected
                } else if row_resp.hovered() {
                    palette.bg_row_hover
                } else if idx % 2 == 1 {
                    palette.bg_row_alt
                } else {
                    Color32::TRANSPARENT
                };
                if bg != Color32::TRANSPARENT {
                    ui.painter()
                        .rect_filled(row_rect, CornerRadius::same(4), bg);
                }

                let painter = ui.painter();
                let mut x = row_rect.min.x + 8.0;
                let cy = row_rect.center().y;

                // Name cell (with indentation, expand chevron, and colored folder/category indicator)
                let name_clip = Rect::from_min_max(
                    Pos2::new(x, row_rect.min.y),
                    Pos2::new(x + col_name_w, row_rect.max.y),
                );
                let indent = (vr.depth as f32 * 16.0).min(160.0);
                let mut nx = x + indent;

                // Expand/collapse chevron hit area for directories
                let mut toggled_expand = false;
                if node.is_dir && !filter.is_active() && !node.children.is_empty() {
                    let chev_rect =
                        Rect::from_center_size(Pos2::new(nx + 7.0, cy), Vec2::splat(16.0));
                    let is_exp = expanded.contains(&vr.node_id);
                    let chev = if is_exp { "v" } else { ">" };
                    painter.text(
                        chev_rect.center(),
                        Align2::CENTER_CENTER,
                        chev,
                        FontId::monospace(11.0),
                        palette.text_muted,
                    );
                    if row_resp.clicked()
                        && row_resp
                            .interact_pointer_pos()
                            .is_some_and(|p| chev_rect.expand(3.0).contains(p))
                    {
                        if is_exp {
                            expanded.remove(&vr.node_id);
                        } else {
                            expanded.insert(vr.node_id);
                        }
                        toggled_expand = true;
                    }
                }
                nx += 16.0;

                // Crisp vector folder / file badge dot
                let badge_col = if node.is_dir {
                    palette.folder_color
                } else {
                    category_color(tree.extensions.category(node.ext_id))
                };
                if node.is_dir {
                    let fr =
                        Rect::from_center_size(Pos2::new(nx + 5.0, cy + 1.0), Vec2::new(11.0, 8.5));
                    painter.rect_filled(fr, CornerRadius::same(2), badge_col);
                    let tab = Rect::from_min_size(
                        Pos2::new(fr.min.x, fr.min.y - 2.0),
                        Vec2::new(5.5, 2.5),
                    );
                    painter.rect_filled(tab, CornerRadius::same(1), badge_col);
                } else {
                    painter.circle_filled(Pos2::new(nx + 5.0, cy), 3.8, badge_col);
                }
                nx += 16.0;

                let label_text = if filter.is_active() {
                    tree.full_path(vr.node_id)
                        .strip_prefix(&tree.root_path)
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_else(|_| node.name.to_string())
                } else if node.is_hardlink_dup {
                    format!("{} [hardlink]", node.name)
                } else if node.is_symlink {
                    format!("{} ->", node.name)
                } else {
                    node.name.to_string()
                };

                let text_col = if node.is_hidden || node.is_hardlink_dup {
                    palette.text_muted
                } else {
                    palette.text_primary
                };
                painter.with_clip_rect(name_clip).text(
                    Pos2::new(nx, cy),
                    Align2::LEFT_CENTER,
                    label_text,
                    FontId::proportional(12.5),
                    text_col,
                );
                x += col_name_w + 4.0;

                // Logical / active size cell
                painter.text(
                    Pos2::new(x + col_size_w - 6.0, cy),
                    Align2::RIGHT_CENTER,
                    format_bytes(node.logical_size, size_unit),
                    FontId::monospace(11.5),
                    if node.is_dir {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    },
                );
                x += col_size_w + 4.0;

                // Allocated size cell
                if !compact {
                    painter.text(
                        Pos2::new(x + col_alloc_w - 6.0, cy),
                        Align2::RIGHT_CENTER,
                        format_bytes(node.allocated_size, size_unit),
                        FontId::monospace(11.5),
                        palette.text_muted,
                    );
                    x += col_alloc_w + 4.0;
                }

                // Inline proportional heat-bar cell (signature TreeSize look!)
                let ratio = if vr.parent_total > 0 {
                    (node.size(size_mode) as f32 / vr.parent_total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bar_outer = Rect::from_min_size(
                    Pos2::new(x + 2.0, cy - 7.5),
                    Vec2::new(col_bar_w - 6.0, 15.0),
                );
                painter.rect_filled(bar_outer, CornerRadius::same(4), palette.bg_card);
                let fill_w = (bar_outer.width() * ratio).max(if ratio > 0.005 { 3.0 } else { 0.0 });
                if fill_w > 0.0 {
                    let bar_fill =
                        Rect::from_min_size(bar_outer.min, Vec2::new(fill_w, bar_outer.height()));
                    let hc = heat_bar_color(ratio);
                    painter.rect_filled(
                        bar_fill,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(hc.r(), hc.g(), hc.b(), 175),
                    );
                }
                painter.text(
                    Pos2::new(bar_outer.max.x - 4.0, cy),
                    Align2::RIGHT_CENTER,
                    format_percent(node.size(size_mode), vr.parent_total),
                    FontId::monospace(10.5),
                    palette.text_primary,
                );
                x += col_bar_w + 4.0;

                // Files count cell
                let fcount = if node.is_dir {
                    format_count(node.file_count)
                } else {
                    "—".to_string()
                };
                painter.text(
                    Pos2::new(x + col_files_w - 6.0, cy),
                    Align2::RIGHT_CENTER,
                    fcount,
                    FontId::monospace(11.0),
                    palette.text_muted,
                );
                x += col_files_w + 4.0;

                // Last Modified cell
                if !compact {
                    painter.text(
                        Pos2::new(x + col_mod_w - 6.0, cy),
                        Align2::RIGHT_CENTER,
                        format_timestamp(node.modified),
                        FontId::monospace(10.5),
                        palette.text_muted,
                    );
                }

                // Row click / double-click
                if !toggled_expand {
                    if row_resp.double_clicked() {
                        if node.is_dir {
                            action = Some(NodeAction::ZoomInto(vr.node_id));
                        } else {
                            action = Some(NodeAction::Open(vr.node_id));
                        }
                    } else if row_resp.clicked() {
                        action = Some(NodeAction::Select(vr.node_id));
                    }
                }

                // Rich right-click context menu
                row_resp.context_menu(|ui| {
                    ui.set_min_width(210.0);
                    ui.label(RichText::new(node.name.as_ref()).strong());
                    ui.separator();
                    if node.is_dir && ui.button(strings.action_zoom_in).clicked() {
                        action = Some(NodeAction::ZoomInto(vr.node_id));
                        ui.close();
                    }
                    if ui.button(strings.action_reveal).clicked() {
                        action = Some(NodeAction::Reveal(vr.node_id));
                        ui.close();
                    }
                    if ui.button(strings.action_open).clicked() {
                        action = Some(NodeAction::Open(vr.node_id));
                        ui.close();
                    }
                    if ui.button(strings.action_copy_path).clicked() {
                        action = Some(NodeAction::CopyPath(vr.node_id));
                        ui.close();
                    }
                    ui.separator();
                    if safe_mode {
                        ui.add_enabled(false, egui::Button::new(strings.action_trash))
                            .on_disabled_hover_text(strings.safe_mode_blocked);
                        ui.add_enabled(false, egui::Button::new(strings.action_delete_perm))
                            .on_disabled_hover_text(strings.safe_mode_blocked);
                    } else {
                        if ui.button(strings.action_trash).clicked() {
                            action = Some(NodeAction::RequestTrash(vr.node_id));
                            ui.close();
                        }
                        if ui
                            .button(RichText::new(strings.action_delete_perm).color(palette.danger))
                            .clicked()
                        {
                            action = Some(NodeAction::RequestDelete(vr.node_id));
                            ui.close();
                        }
                    }
                });
            }
        });

    action
}

fn header_button(
    ui: &mut Ui,
    label: &str,
    col: SortColumn,
    active_col: &mut SortColumn,
    asc: &mut bool,
    width: f32,
) {
    let indicator = if *active_col == col {
        if *asc { " ^" } else { " v" }
    } else {
        ""
    };
    let text = format!("{label}{indicator}");
    let btn = egui::Button::new(RichText::new(text).strong().size(11.5)).frame(false);
    if ui.add_sized([width, 20.0], btn).clicked() {
        if *active_col == col {
            *asc = !*asc;
        } else {
            *active_col = col;
            *asc = matches!(col, SortColumn::Name | SortColumn::Extension);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_tree_rows(
    tree: &ScanTree,
    dir_id: NodeId,
    depth: usize,
    expanded: &HashSet<NodeId>,
    sort_col: SortColumn,
    sort_asc: bool,
    size_mode: SizeMode,
    out: &mut Vec<VisibleRow>,
) {
    let parent_total = tree.node(dir_id).size(size_mode).max(1);
    let children = tree.sorted_children(dir_id, sort_col, sort_asc, size_mode);
    for cid in children {
        out.push(VisibleRow {
            node_id: cid,
            depth,
            parent_total,
        });
        if tree.node(cid).is_dir && expanded.contains(&cid) {
            collect_tree_rows(
                tree,
                cid,
                depth + 1,
                expanded,
                sort_col,
                sort_asc,
                size_mode,
                out,
            );
        }
    }
}
