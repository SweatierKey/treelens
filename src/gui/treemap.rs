use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::core::format::{SizeMode, SizeUnit, format_bytes, format_count, format_percent};
use crate::core::model::{NodeId, ScanTree};
use crate::gui::theme::{Palette, branch_color, category_color, darken, lighten};
use crate::i18n::Strings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreemapColorMode {
    #[default]
    ByCategory,
    ByFolder,
}

#[derive(Debug, Clone, Default)]
pub struct TreemapInteraction {
    pub clicked: Option<NodeId>,
    pub double_clicked_dir: Option<NodeId>,
    pub right_clicked: Option<NodeId>,
}

struct LayoutTile {
    node_id: NodeId,
    rect: Rect,
    color: Color32,
    is_dir_frame: bool,
}

/// Interactive Bruls-Huizing-van Wijk Squarified Cushion Treemap widget.
#[allow(clippy::too_many_arguments)]
pub fn show_treemap(
    ui: &mut Ui,
    tree: &ScanTree,
    focus_root: NodeId,
    selected: Option<NodeId>,
    size_mode: SizeMode,
    size_unit: SizeUnit,
    color_mode: TreemapColorMode,
    palette: Palette,
    strings: &Strings,
) -> TreemapInteraction {
    let mut interaction = TreemapInteraction::default();

    let avail = ui.available_size();
    let desired = Vec2::new(avail.x.max(200.0), avail.y.max(200.0));
    let (response, painter) = ui.allocate_painter(desired, Sense::click());
    let outer = response.rect;

    // Background frame
    painter.rect_filled(outer, CornerRadius::same(8), palette.bg_card);
    painter.rect_stroke(
        outer,
        CornerRadius::same(8),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );

    let inner = outer.shrink(4.0);
    let root_node = tree.node(focus_root);
    let root_total = root_node.size(size_mode);
    if root_total == 0 {
        painter.text(
            inner.center(),
            Align2::CENTER_CENTER,
            "Empty folder (0 B)",
            FontId::proportional(14.0),
            palette.text_muted,
        );
        return interaction;
    }

    let mut tiles: Vec<LayoutTile> = Vec::with_capacity(512);
    layout_recursive(
        tree, focus_root, inner, 0, 3, 0, size_mode, color_mode, &mut tiles,
    );

    let pointer_pos = response.hover_pos();
    let mut hovered_node: Option<NodeId> = None;

    // Draw directory frames first, then leaf tiles so nested blocks are crisp
    for tile in &tiles {
        let is_selected = selected == Some(tile.node_id);
        let is_hovered = pointer_pos.is_some_and(|p| tile.rect.contains(p));
        if is_hovered {
            hovered_node = Some(tile.node_id);
        }

        if tile.is_dir_frame {
            let fill = darken(tile.color, 0.32);
            painter.rect_filled(tile.rect, CornerRadius::same(4), fill);
            let stroke_col = if is_selected {
                Color32::WHITE
            } else {
                darken(tile.color, 0.65)
            };
            painter.rect_stroke(
                tile.rect,
                CornerRadius::same(4),
                Stroke::new(if is_selected { 2.0 } else { 1.0 }, stroke_col),
                StrokeKind::Inside,
            );
            // Folder header label if tall enough
            if tile.rect.width() > 64.0 && tile.rect.height() > 26.0 {
                let n = tree.node(tile.node_id);
                let label = format!("{}  {}", n.name, format_bytes(n.size(size_mode), size_unit));
                let clip_rect = Rect::from_min_max(
                    tile.rect.min + Vec2::new(5.0, 2.0),
                    Pos2::new(
                        tile.rect.max.x - 4.0,
                        (tile.rect.min.y + 16.0).min(tile.rect.max.y),
                    ),
                );
                let clipped = painter.with_clip_rect(clip_rect);
                clipped.text(
                    Pos2::new(tile.rect.min.x + 6.0, tile.rect.min.y + 3.0),
                    Align2::LEFT_TOP,
                    label,
                    FontId::proportional(11.0),
                    Color32::from_rgb(236, 244, 250),
                );
            }
        } else {
            // Leaf / terminal cushion tile
            let base = if is_hovered {
                lighten(tile.color, 0.22)
            } else {
                tile.color
            };
            let fill = darken(base, 0.82);
            painter.rect_filled(tile.rect, CornerRadius::same(3), fill);

            // Top-left specular cushion bevel for subtle 3D depth
            if tile.rect.width() > 6.0 && tile.rect.height() > 6.0 {
                let highlight = lighten(base, 0.25);
                let hl_col = Color32::from_rgba_unmultiplied(
                    highlight.r(),
                    highlight.g(),
                    highlight.b(),
                    95,
                );
                painter.line_segment(
                    [
                        Pos2::new(tile.rect.min.x + 2.0, tile.rect.min.y + 1.5),
                        Pos2::new(tile.rect.max.x - 2.0, tile.rect.min.y + 1.5),
                    ],
                    Stroke::new(1.5, hl_col),
                );
                painter.line_segment(
                    [
                        Pos2::new(tile.rect.min.x + 1.5, tile.rect.min.y + 2.0),
                        Pos2::new(tile.rect.min.x + 1.5, tile.rect.max.y - 2.0),
                    ],
                    Stroke::new(1.5, hl_col),
                );
            }

            let border_col = if is_selected {
                Color32::WHITE
            } else if is_hovered {
                Color32::from_rgb(248, 250, 252)
            } else {
                darken(base, 0.45)
            };
            painter.rect_stroke(
                tile.rect,
                CornerRadius::same(3),
                Stroke::new(
                    if is_selected || is_hovered { 2.0 } else { 0.8 },
                    border_col,
                ),
                StrokeKind::Inside,
            );

            // Draw text inside tile when space permits
            if tile.rect.width() > 54.0 && tile.rect.height() > 22.0 {
                let n = tree.node(tile.node_id);
                let clipped = painter.with_clip_rect(tile.rect.shrink(3.0));
                clipped.text(
                    tile.rect.min + Vec2::new(5.0, 4.0),
                    Align2::LEFT_TOP,
                    n.name.as_ref(),
                    FontId::proportional(11.5),
                    Color32::WHITE,
                );
                if tile.rect.height() > 36.0 {
                    clipped.text(
                        tile.rect.min + Vec2::new(5.0, 19.0),
                        Align2::LEFT_TOP,
                        format_bytes(n.size(size_mode), size_unit),
                        FontId::proportional(10.0),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                    );
                }
            }
        }
    }

    // Handle pointer clicks
    if let Some(hid) = hovered_node {
        if response.double_clicked() {
            let n = tree.node(hid);
            if n.is_dir {
                interaction.double_clicked_dir = Some(hid);
            } else if let Some(parent) = n.parent
                && parent != focus_root
            {
                interaction.double_clicked_dir = Some(parent);
            }
        } else if response.clicked() {
            interaction.clicked = Some(hid);
        } else if response.secondary_clicked() {
            interaction.right_clicked = Some(hid);
        }

        // Rich floating hover tooltip
        let n = tree.node(hid);
        let cat = tree.extensions.category(n.ext_id);
        response.on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(420.0);
            ui.strong(n.name.as_ref());
            ui.label(
                egui::RichText::new(tree.full_path(hid).to_string_lossy().as_ref())
                    .small()
                    .color(palette.text_muted),
            );
            ui.separator();
            egui::Grid::new("tm_tip_grid")
                .num_columns(2)
                .spacing([14.0, 3.0])
                .show(ui, |ui| {
                    ui.label(strings.col_size);
                    ui.strong(format!(
                        "{} ({})",
                        format_bytes(n.logical_size, size_unit),
                        format_percent(n.size(size_mode), root_total)
                    ));
                    ui.end_row();

                    ui.label(strings.col_allocated);
                    ui.label(format_bytes(n.allocated_size, size_unit));
                    ui.end_row();

                    if n.is_dir {
                        ui.label(strings.col_files);
                        ui.label(format!(
                            "{} / {} {}",
                            format_count(n.file_count),
                            format_count(n.dir_count),
                            strings.folders_label.to_lowercase()
                        ));
                        ui.end_row();
                    } else {
                        ui.label(strings.col_category);
                        ui.label(strings.category_name(cat));
                        ui.end_row();
                    }
                });
        });
    }

    interaction
}

#[allow(clippy::too_many_arguments)]
fn layout_recursive(
    tree: &ScanTree,
    dir_id: NodeId,
    bounds: Rect,
    depth: usize,
    max_depth: usize,
    branch_idx: usize,
    size_mode: SizeMode,
    color_mode: TreemapColorMode,
    out: &mut Vec<LayoutTile>,
) {
    if bounds.width() < 4.0 || bounds.height() < 4.0 || out.len() > 2000 {
        return;
    }

    let node = tree.node(dir_id);
    let mut items: Vec<(NodeId, f64)> = node
        .children
        .iter()
        .copied()
        .filter_map(|cid| {
            let c = tree.node(cid);
            if c.removed {
                return None;
            }
            let s = c.size(size_mode);
            if s > 0 { Some((cid, s as f64)) } else { None }
        })
        .collect();

    if items.is_empty() {
        return;
    }

    items.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    // Cap tiny tail items per level to keep layout ultra-smooth
    items.truncate(120);

    let placed = squarify(&items, bounds);

    for (idx, (cid, rect)) in placed.into_iter().enumerate() {
        if rect.width() < 2.0 || rect.height() < 2.0 {
            continue;
        }
        let c = tree.node(cid);
        let active_branch = if depth == 0 { idx } else { branch_idx };
        let color = match color_mode {
            TreemapColorMode::ByCategory => {
                if c.is_dir {
                    branch_color(active_branch)
                } else {
                    category_color(tree.extensions.category(c.ext_id))
                }
            }
            TreemapColorMode::ByFolder => branch_color(active_branch),
        };

        let inset = rect.shrink(1.0);
        if inset.width() < 2.0 || inset.height() < 2.0 {
            continue;
        }

        let can_recurse = c.is_dir
            && depth < max_depth
            && inset.width() > 36.0
            && inset.height() > 30.0
            && !c.children.is_empty();

        if can_recurse {
            out.push(LayoutTile {
                node_id: cid,
                rect: inset,
                color,
                is_dir_frame: true,
            });
            let header_h = if inset.height() > 34.0 && inset.width() > 64.0 {
                17.0
            } else {
                3.0
            };
            let child_bounds = Rect::from_min_max(
                Pos2::new(inset.min.x + 2.5, inset.min.y + header_h),
                Pos2::new(inset.max.x - 2.5, inset.max.y - 2.5),
            );
            layout_recursive(
                tree,
                cid,
                child_bounds,
                depth + 1,
                max_depth,
                active_branch,
                size_mode,
                color_mode,
                out,
            );
        } else {
            out.push(LayoutTile {
                node_id: cid,
                rect: inset,
                color,
                is_dir_frame: false,
            });
        }
    }
}

/// Bruls-Huizing-van Wijk Squarified Treemap layout algorithm.
/// Produces near-square rectangles for maximal visual readability.
fn squarify(items: &[(NodeId, f64)], bounds: Rect) -> Vec<(NodeId, Rect)> {
    let total: f64 = items.iter().map(|(_, v)| *v).sum();
    if total <= 0.0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return Vec::new();
    }

    let area_total = bounds.width() as f64 * bounds.height() as f64;
    let scaled: Vec<(NodeId, f64)> = items
        .iter()
        .map(|&(id, v)| (id, (v / total) * area_total))
        .collect();

    let mut result = Vec::with_capacity(scaled.len());
    let mut rem = bounds;
    let mut i = 0;

    while i < scaled.len() {
        let short_side = rem.width().min(rem.height()) as f64;
        if short_side <= 0.5 {
            break;
        }

        let mut row: Vec<(NodeId, f64)> = vec![scaled[i]];
        let mut row_sum = scaled[i].1;
        i += 1;

        while i < scaled.len() {
            let cur_worst = worst_aspect(&row, row_sum, short_side);
            let next_sum = row_sum + scaled[i].1;
            row.push(scaled[i]);
            let next_worst = worst_aspect(&row, next_sum, short_side);
            if next_worst <= cur_worst {
                row_sum = next_sum;
                i += 1;
            } else {
                row.pop();
                break;
            }
        }

        // Lay out this row along the shorter side of `rem`
        let horizontal_strip = rem.width() >= rem.height();
        if horizontal_strip {
            let strip_w = (row_sum / rem.height() as f64) as f32;
            let mut y = rem.min.y;
            for (nid, area) in row {
                let h = if strip_w > 0.0 {
                    (area / strip_w as f64) as f32
                } else {
                    0.0
                };
                let r = Rect::from_min_max(
                    Pos2::new(rem.min.x, y),
                    Pos2::new((rem.min.x + strip_w).min(rem.max.x), (y + h).min(rem.max.y)),
                );
                result.push((nid, r));
                y += h;
            }
            rem.min.x = (rem.min.x + strip_w).min(rem.max.x);
        } else {
            let strip_h = (row_sum / rem.width() as f64) as f32;
            let mut x = rem.min.x;
            for (nid, area) in row {
                let w = if strip_h > 0.0 {
                    (area / strip_h as f64) as f32
                } else {
                    0.0
                };
                let r = Rect::from_min_max(
                    Pos2::new(x, rem.min.y),
                    Pos2::new((x + w).min(rem.max.x), (rem.min.y + strip_h).min(rem.max.y)),
                );
                result.push((nid, r));
                x += w;
            }
            rem.min.y = (rem.min.y + strip_h).min(rem.max.y);
        }
    }

    result
}

fn worst_aspect(row: &[(NodeId, f64)], sum: f64, side: f64) -> f64 {
    if row.is_empty() || sum <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let mut min_a = f64::INFINITY;
    let mut max_a = 0.0f64;
    for &(_, a) in row {
        if a > 0.0 {
            min_a = min_a.min(a);
            max_a = max_a.max(a);
        }
    }
    if min_a <= 0.0 || min_a.is_infinite() {
        return f64::INFINITY;
    }
    let s2 = sum * sum;
    let w2 = side * side;
    ((w2 * max_a) / s2).max(s2 / (w2 * min_a))
}
