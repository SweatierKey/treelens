use egui::{Color32, CornerRadius, Stroke, Visuals};

use crate::core::model::FileCategory;

/// Application theme palette (Dark Slate or Crisp Light).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_app: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_row_alt: Color32,
    pub bg_row_selected: Color32,
    pub bg_row_hover: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_secondary: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub safe_bg: Color32,
    pub safe_fg: Color32,
    pub folder_color: Color32,
}

impl AppTheme {
    pub fn palette(self) -> Palette {
        match self {
            AppTheme::Dark => Palette {
                bg_app: Color32::from_rgb(13, 18, 26),
                bg_panel: Color32::from_rgb(19, 26, 37),
                bg_card: Color32::from_rgb(24, 33, 47),
                bg_row_alt: Color32::from_rgb(18, 25, 36),
                bg_row_selected: Color32::from_rgba_unmultiplied(16, 185, 129, 52),
                bg_row_hover: Color32::from_rgba_unmultiplied(56, 189, 248, 28),
                border: Color32::from_rgb(38, 50, 68),
                text_primary: Color32::from_rgb(236, 242, 248),
                text_muted: Color32::from_rgb(142, 158, 178),
                accent: Color32::from_rgb(16, 185, 129),
                accent_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 40),
                accent_secondary: Color32::from_rgb(6, 182, 212),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
                safe_bg: Color32::from_rgb(6, 78, 59),
                safe_fg: Color32::from_rgb(110, 231, 183),
                folder_color: Color32::from_rgb(56, 189, 248),
            },
            AppTheme::Light => Palette {
                bg_app: Color32::from_rgb(244, 247, 251),
                bg_panel: Color32::from_rgb(255, 255, 255),
                bg_card: Color32::from_rgb(248, 250, 252),
                bg_row_alt: Color32::from_rgba_unmultiplied(15, 23, 42, 9),
                bg_row_selected: Color32::from_rgba_unmultiplied(16, 185, 129, 44),
                bg_row_hover: Color32::from_rgba_unmultiplied(14, 165, 233, 24),
                border: Color32::from_rgb(216, 224, 235),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(94, 109, 130),
                accent: Color32::from_rgb(5, 150, 105),
                accent_soft: Color32::from_rgba_unmultiplied(5, 150, 105, 32),
                accent_secondary: Color32::from_rgb(2, 132, 199),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
                safe_bg: Color32::from_rgb(209, 250, 229),
                safe_fg: Color32::from_rgb(6, 95, 70),
                folder_color: Color32::from_rgb(2, 132, 199),
            },
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = match self {
            AppTheme::Dark => Visuals::dark(),
            AppTheme::Light => Visuals::light(),
        };
        visuals.panel_fill = p.bg_app;
        visuals.window_fill = p.bg_panel;
        visuals.extreme_bg_color = p.bg_card;
        visuals.faint_bg_color = p.bg_panel;
        visuals.selection.bg_fill = p.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.noninteractive.bg_fill = p.bg_panel;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
        visuals.widgets.inactive.bg_fill = p.bg_card;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.bg_fill = p.bg_row_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = p.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0, p.border);

        ctx.set_visuals(visuals);
    }
}

/// Distinct, accessible color per semantic [`FileCategory`].
pub fn category_color(cat: FileCategory) -> Color32 {
    match cat {
        FileCategory::Video => Color32::from_rgb(236, 72, 153), // Rose/Pink
        FileCategory::Image => Color32::from_rgb(139, 92, 246), // Violet
        FileCategory::Archive => Color32::from_rgb(245, 158, 11), // Amber
        FileCategory::DiskImage => Color32::from_rgb(239, 68, 68), // Crimson Red
        FileCategory::Audio => Color32::from_rgb(168, 85, 247), // Purple
        FileCategory::Code => Color32::from_rgb(16, 185, 129),  // Emerald
        FileCategory::Document => Color32::from_rgb(56, 189, 248), // Sky Blue
        FileCategory::Executable => Color32::from_rgb(20, 184, 166), // Teal
        FileCategory::Database => Color32::from_rgb(249, 115, 22), // Orange
        FileCategory::Font => Color32::from_rgb(132, 204, 22),  // Lime
        FileCategory::Other => Color32::from_rgb(100, 116, 139), // Cool Slate
    }
}

/// Heat-gradient color for proportional disk-usage bars (0.0 -> emerald, 0.5 -> amber, 1.0 -> coral red).
pub fn heat_bar_color(ratio: f32) -> Color32 {
    let t = ratio.clamp(0.0, 1.0);
    if t < 0.45 {
        let u = t / 0.45;
        lerp_color(
            Color32::from_rgb(16, 185, 129),
            Color32::from_rgb(6, 182, 212),
            u,
        )
    } else if t < 0.78 {
        let u = (t - 0.45) / 0.33;
        lerp_color(
            Color32::from_rgb(6, 182, 212),
            Color32::from_rgb(245, 158, 11),
            u,
        )
    } else {
        let u = (t - 0.78) / 0.22;
        lerp_color(
            Color32::from_rgb(245, 158, 11),
            Color32::from_rgb(239, 68, 68),
            u,
        )
    }
}

/// Distinct palette for folder-based coloring in treemap and sunburst charts.
pub fn branch_color(index: usize) -> Color32 {
    const PALETTE: [Color32; 12] = [
        Color32::from_rgb(16, 185, 129),
        Color32::from_rgb(14, 165, 233),
        Color32::from_rgb(139, 92, 246),
        Color32::from_rgb(245, 158, 11),
        Color32::from_rgb(236, 72, 153),
        Color32::from_rgb(20, 184, 166),
        Color32::from_rgb(249, 115, 22),
        Color32::from_rgb(99, 102, 241),
        Color32::from_rgb(234, 179, 8),
        Color32::from_rgb(239, 68, 68),
        Color32::from_rgb(56, 189, 248),
        Color32::from_rgb(132, 204, 22),
    ];
    PALETTE[index % PALETTE.len()]
}

pub fn darken(c: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (c.r() as f32 * f) as u8,
        (c.g() as f32 * f) as u8,
        (c.b() as f32 * f) as u8,
        c.a(),
    )
}

pub fn lighten(c: Color32, amount: f32) -> Color32 {
    let a = amount.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (c.r() as f32 + (255.0 - c.r() as f32) * a) as u8,
        (c.g() as f32 + (255.0 - c.g() as f32) * a) as u8,
        (c.b() as f32 + (255.0 - c.b() as f32) * a) as u8,
        c.a(),
    )
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}
