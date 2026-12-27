use std::f32::consts::TAU;

use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use crate::core::format::{SizeMode, SizeUnit, format_bytes, format_count, format_percent};
use crate::core::model::{NodeId, ScanTree};
use crate::gui::theme::{Palette, branch_color, category_color, darken, lighten};
use crate::i18n::Strings;

#[derive(Debug, Clone, Default)]
pub struct SunburstInteraction {
    pub clicked_dir: Option<NodeId>,
    pub clicked_file: Option<NodeId>,
    pub go_up: bool,
}

struct ArcSegment {
    node_id: NodeId,
    start_angle: f32,
    end_angle: f32,
    r_inner: f32,
    r_outer: f32,
    color: Color32,
}

/// Interactive concentric Sunburst / Rings disk-usage chart (Filelight / Baobab style).
#[allow(clippy::too_many_arguments)]
pub fn show_sunburst(
    ui: &mut Ui,
    tree: &ScanTree,
    focus_root: NodeId,
    selected: Option<NodeId>,
    size_mode: SizeMode,
    size_unit: SizeUnit,
    palette: Palette,
    strings: &Strings,
) -> SunburstInteraction {
    let mut interaction = SunburstInteraction::default();

    let avail = ui.available_size();
    let desired = Vec2::new(avail.x.max(260.0), avail.y.max(260.0));
    let (response, painter) = ui.allocate_painter(desired, Sense::click());
    let rect = response.rect;

    painter.rect_filled(rect, CornerRadius::same(8), palette.bg_card);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );

    let root = tree.node(focus_root);
    let total = root.size(size_mode);
    if total == 0 {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Empty folder (0 B)",
            FontId::proportional(14.0),
            palette.text_muted,
        );
        return interaction;
    }

    let center = rect.center();
    let max_radius = (rect.width().min(rect.height()) * 0.45).max(80.0);
    let inner_hole = max_radius * 0.27;
    let max_rings = 4usize;
    let ring_step = (max_radius - inner_hole) / max_rings as f32;

    let mut segments: Vec<ArcSegment> = Vec::with_capacity(256);
    collect_arcs(
        tree,
        focus_root,
        -std::f32::consts::FRAC_PI_2,
        TAU,
        0,
        max_rings,
        inner_hole,
        ring_step,
        0,
        size_mode,
        &mut segments,
    );

    // Hit-test pointer in polar coordinates
    let pointer = response.hover_pos();
    let mut hovered_seg: Option<NodeId> = None;
    let mut hovering_center = false;

    if let Some(p) = pointer {
        let delta = p - center;
        let dist = delta.length();
        if dist <= inner_hole {
            hovering_center = true;
        } else if dist <= max_radius {
            let mut angle = delta.y.atan2(delta.x);
            if angle < -std::f32::consts::FRAC_PI_2 {
                angle += TAU;
            }
            for seg in &segments {
                if dist >= seg.r_inner
                    && dist <= seg.r_outer
                    && angle >= seg.start_angle
                    && angle <= seg.end_angle
                {
                    hovered_seg = Some(seg.node_id);
                    break;
                }
            }
        }
    }

    // Draw all arc segments cleanly via triangle strip meshes
    for seg in &segments {
        let is_hov = hovered_seg == Some(seg.node_id);
        let is_sel = selected == Some(seg.node_id);
        let fill = if is_hov {
            lighten(seg.color, 0.25)
        } else if is_sel {
            lighten(seg.color, 0.14)
        } else {
            seg.color
        };

        let gap_r = 1.4;
        let mesh = build_arc_mesh(
            center,
            seg.r_inner + gap_r * 0.5,
            seg.r_outer - gap_r * 0.5,
            seg.start_angle + 0.004,
            (seg.end_angle - 0.004).max(seg.start_angle + 0.005),
            fill,
        );
        painter.add(Shape::mesh(mesh));

        // Optional radial label for wide top-level segments
        let span = seg.end_angle - seg.start_angle;
        if span > 0.32 && (seg.r_outer - seg.r_inner) > 26.0 {
            let mid_a = (seg.start_angle + seg.end_angle) * 0.5;
            let mid_r = (seg.r_inner + seg.r_outer) * 0.5;
            let pos = center + Vec2::new(mid_a.cos() * mid_r, mid_a.sin() * mid_r);
            let name = tree.node(seg.node_id).name.as_ref();
            let short = if name.chars().count() > 14 {
                format!("{}…", name.chars().take(13).collect::<String>())
            } else {
                name.to_string()
            };
            painter.text(
                pos,
                Align2::CENTER_CENTER,
                short,
                FontId::proportional(10.5),
                Color32::WHITE,
            );
        }
    }

    // Center hub circle
    let hub_fill = if hovering_center && focus_root != 0 {
        palette.bg_row_hover
    } else {
        palette.bg_panel
    };
    painter.circle_filled(center, inner_hole - 2.0, hub_fill);
    painter.circle_stroke(center, inner_hole - 2.0, Stroke::new(1.5, palette.border));

    let center_node = hovered_seg.map(|id| tree.node(id)).unwrap_or(root);
    let title_str = if center_node.name.chars().count() > 18 {
        format!("{}…", center_node.name.chars().take(17).collect::<String>())
    } else {
        center_node.name.to_string()
    };
    painter.text(
        center + Vec2::new(0.0, -14.0),
        Align2::CENTER_CENTER,
        title_str,
        FontId::proportional(13.0),
        palette.text_primary,
    );
    painter.text(
        center + Vec2::new(0.0, 5.0),
        Align2::CENTER_CENTER,
        format_bytes(center_node.size(size_mode), size_unit),
        FontId::proportional(15.0),
        palette.accent,
    );
    painter.text(
        center + Vec2::new(0.0, 23.0),
        Align2::CENTER_CENTER,
        format_percent(center_node.size(size_mode), total),
        FontId::proportional(11.0),
        palette.text_muted,
    );

    // Click interactions
    if response.clicked() {
        if hovering_center && focus_root != 0 {
            interaction.go_up = true;
        } else if let Some(hid) = hovered_seg {
            if tree.node(hid).is_dir {
                interaction.clicked_dir = Some(hid);
            } else {
                interaction.clicked_file = Some(hid);
            }
        }
    }

    if let Some(hid) = hovered_seg {
        let n = tree.node(hid);
        response.on_hover_ui_at_pointer(|ui| {
            ui.strong(n.name.as_ref());
            ui.label(
                egui::RichText::new(tree.full_path(hid).to_string_lossy().as_ref())
                    .small()
                    .color(palette.text_muted),
            );
            ui.separator();
            ui.label(format!(
                "{}: {} ({})",
                strings.col_size,
                format_bytes(n.size(size_mode), size_unit),
                format_percent(n.size(size_mode), total)
            ));
            if n.is_dir {
                ui.label(format!(
                    "{}: {}  |  {}: {}",
                    strings.files_label,
                    format_count(n.file_count),
                    strings.folders_label,
                    format_count(n.dir_count)
                ));
            }
        });
    }

    interaction
}

#[allow(clippy::too_many_arguments)]
fn collect_arcs(
    tree: &ScanTree,
    dir_id: NodeId,
    start_angle: f32,
    sweep: f32,
    ring: usize,
    max_rings: usize,
    inner_hole: f32,
    ring_step: f32,
    branch_idx: usize,
    size_mode: SizeMode,
    out: &mut Vec<ArcSegment>,
) {
    if ring >= max_rings || sweep < 0.015 {
        return;
    }
    let dir = tree.node(dir_id);
    let total = dir.size(size_mode) as f64;
    if total <= 0.0 {
        return;
    }

    let r_inner = inner_hole + ring as f32 * ring_step;
    let r_outer = r_inner + ring_step;

    let mut cur_angle = start_angle;
    for (idx, &cid) in dir.children.iter().enumerate() {
        let c = tree.node(cid);
        if c.removed {
            continue;
        }
        let sz = c.size(size_mode) as f64;
        if sz <= 0.0 {
            continue;
        }
        let child_sweep = (sz / total) as f32 * sweep;
        if child_sweep < 0.012 {
            cur_angle += child_sweep;
            continue;
        }

        let active_branch = if ring == 0 { idx } else { branch_idx };
        let base_color = if c.is_dir {
            darken(branch_color(active_branch), 1.0 - ring as f32 * 0.11)
        } else {
            category_color(tree.extensions.category(c.ext_id))
        };

        out.push(ArcSegment {
            node_id: cid,
            start_angle: cur_angle,
            end_angle: cur_angle + child_sweep,
            r_inner,
            r_outer,
            color: base_color,
        });

        if c.is_dir {
            collect_arcs(
                tree,
                cid,
                cur_angle,
                child_sweep,
                ring + 1,
                max_rings,
                inner_hole,
                ring_step,
                active_branch,
                size_mode,
                out,
            );
        }

        cur_angle += child_sweep;
    }
}

fn build_arc_mesh(
    center: Pos2,
    r_inner: f32,
    r_outer: f32,
    start_a: f32,
    end_a: f32,
    color: Color32,
) -> Mesh {
    let span = (end_a - start_a).max(0.001);
    let steps = ((span * r_outer / 5.0).ceil() as usize).clamp(3, 72);

    let mut mesh = Mesh::default();
    let uv = egui::epaint::WHITE_UV;

    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_a + span * t;
        let (sin_a, cos_a) = a.sin_cos();
        let p_in = center + Vec2::new(cos_a * r_inner, sin_a * r_inner);
        let p_out = center + Vec2::new(cos_a * r_outer, sin_a * r_outer);

        mesh.vertices.push(Vertex {
            pos: p_in,
            uv,
            color: darken(color, 0.88),
        });
        mesh.vertices.push(Vertex {
            pos: p_out,
            uv,
            color,
        });
    }

    for i in 0..steps as u32 {
        let base = i * 2;
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 3, base + 2]);
    }

    mesh
}
