//! Vector logos for Antigravity, Claude Code, and the hybrid AgentCompGUI icon.

use super::theme::{ACCENT_AG, ACCENT_CLAUDE};
use crate::core::model::Agent;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

/// Draw a clean vector Antigravity logo (ascending delta + orbital ring) inside `rect`.
pub fn draw_antigravity_logo(painter: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;

    // Soft cobalt halo
    painter.circle_filled(c, r * 1.05, Color32::from_rgba_unmultiplied(44, 95, 168, 24));
    painter.circle_stroke(c, r * 0.92, Stroke::new((r * 0.11).max(1.2), ACCENT_AG));

    // Inner ascending A-delta chevron
    let top = Pos2::new(c.x, c.y - r * 0.56);
    let left = Pos2::new(c.x - r * 0.46, c.y + r * 0.42);
    let right = Pos2::new(c.x + r * 0.46, c.y + r * 0.42);
    let notch = Pos2::new(c.x, c.y + r * 0.14);

    painter.add(Shape::convex_polygon(
        vec![top, right, notch, left],
        ACCENT_AG,
        Stroke::NONE,
    ));

    // Small orbital accent dot
    let dot = Pos2::new(c.x + r * 0.62, c.y - r * 0.62);
    painter.circle_filled(dot, (r * 0.14).max(1.8), Color32::from_rgb(78, 145, 224));
}

/// Draw a clean vector Claude Code logo (warm terracotta radial starburst) inside `rect`.
pub fn draw_claude_logo(painter: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.46;

    // Soft terracotta halo
    painter.circle_filled(c, r * 1.02, Color32::from_rgba_unmultiplied(198, 93, 59, 24));

    let rays = 10;
    let stroke_w = (r * 0.19).max(1.6);
    for i in 0..rays {
        let angle = (i as f32 / rays as f32) * TAU - 0.25;
        let len = if i % 2 == 0 { r * 0.92 } else { r * 0.68 };
        let inner = Pos2::new(c.x + angle.cos() * (r * 0.18), c.y + angle.sin() * (r * 0.18));
        let outer = Pos2::new(c.x + angle.cos() * len, c.y + angle.sin() * len);
        painter.line_segment([inner, outer], Stroke::new(stroke_w, ACCENT_CLAUDE));
    }
    painter.circle_filled(c, (r * 0.22).max(2.0), ACCENT_CLAUDE);
}

/// Draw the AgentCompGUI emblem (Icon A: Dual Benchmark Pillars) inside `rect`.
pub fn draw_hybrid_logo(painter: &egui::Painter, rect: Rect) {
    let w = rect.width();
    let h = rect.height();
    let x0 = rect.left();
    let y0 = rect.top();
    let sx = |u: f32| x0 + (u / 128.0) * w;
    let sy = |v: f32| y0 + (v / 128.0) * h;

    // Dark slate squircle badge
    let bg = Color32::from_rgb(30, 41, 59);
    let border = Color32::from_rgb(51, 65, 85);
    painter.rect_filled(rect, w * 0.22, bg);
    painter.rect_stroke(
        rect,
        w * 0.22,
        Stroke::new((w * 0.025).max(1.0), border),
        egui::StrokeKind::Inside,
    );

    // Left Cobalt Benchmark Pillar + Upward Chevron
    let left_pillar = Rect::from_min_max(Pos2::new(sx(28.0), sy(44.0)), Pos2::new(sx(52.0), sy(98.0)));
    painter.rect_filled(left_pillar, CornerRadius::same(((w * 0.055).round() as u8).max(2)), Color32::from_rgb(59, 130, 246));
    painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(sx(40.0), sy(24.0)),
            Pos2::new(sx(54.0), sy(38.0)),
            Pos2::new(sx(26.0), sy(38.0)),
        ],
        Color32::from_rgb(147, 197, 253),
        Stroke::NONE,
    ));

    // Center Fulcrum / Balance Line
    let fulcrum = Rect::from_min_max(Pos2::new(sx(62.0), sy(24.0)), Pos2::new(sx(66.0), sy(104.0)));
    painter.rect_filled(fulcrum, CornerRadius::same(1), Color32::from_rgba_unmultiplied(248, 250, 252, 72));

    // Right Terracotta Benchmark Pillar + Accent Dot
    let right_pillar = Rect::from_min_max(Pos2::new(sx(76.0), sy(30.0)), Pos2::new(sx(100.0), sy(98.0)));
    painter.rect_filled(right_pillar, CornerRadius::same(((w * 0.055).round() as u8).max(2)), Color32::from_rgb(234, 88, 12));
    painter.circle_filled(Pos2::new(sx(88.0), sy(106.0)), (w * 0.04).max(1.4), Color32::from_rgb(253, 186, 116));
}

/// Allocate and paint an agent's vector logo at `size` px.
pub fn agent_logo_widget(ui: &mut egui::Ui, agent: Agent, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        match agent {
            Agent::Antigravity => draw_antigravity_logo(painter, rect),
            Agent::Claude => draw_claude_logo(painter, rect),
        }
    }
    resp
}

/// Allocate and paint the hybrid app logo at `size` px.
pub fn hybrid_logo_widget(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        draw_hybrid_logo(ui.painter(), rect);
    }
    resp
}

/// Embedded SVG of the hybrid Antigravity + Claude Code icon.
pub const HYBRID_ICON_SVG: &str = include_str!("../../assets/agentcompgui-icon.svg");

/// On Linux/Wayland (e.g. KDE Plasma), the compositor ignores `ViewportBuilder::with_icon`
/// and resolves the titlebar/taskbar icon from `<app_id>.desktop` + hicolor icons.
/// Best-effort install into `~/.local/share/` so the app shows our hybrid logo instead of 'W'.
pub fn ensure_linux_desktop_icon() {
    #[cfg(target_os = "linux")]
    {
        let Some(data_dir) = dirs::data_local_dir() else { return };
        let icon_dir = data_dir.join("icons/hicolor/scalable/apps");
        let app_dir = data_dir.join("applications");
        let _ = std::fs::create_dir_all(&icon_dir);
        let _ = std::fs::create_dir_all(&app_dir);

        let icon_path = icon_dir.join("agentcompgui.svg");
        let _ = std::fs::write(&icon_path, HYBRID_ICON_SVG);

        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.into_os_string().into_string().ok())
            .unwrap_or_else(|| "agentcompgui".to_string());

        let desktop = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=AgentCompGUI\n\
             Comment=Dual-Agent Starter & Onboarding Kit (Antigravity + Claude Code)\n\
             Exec={exe}\n\
             Icon={}\n\
             StartupWMClass=agentcompgui\n\
             Terminal=false\n\
             Categories=Development;Utility;\n",
            icon_path.display()
        );
        let _ = std::fs::write(app_dir.join("agentcompgui.desktop"), desktop);
    }
}

/// Generate a 64x64 RGBA `egui::IconData` blending the Antigravity & Claude Code logos.
pub fn hybrid_app_icon() -> egui::IconData {
    let size = 64_u32;
    let rgba = render_hybrid_icon_rgba(size);
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

/// Render Icon A (Dual Benchmark Pillars) to an RGBA buffer of `size x size`.
pub fn render_hybrid_icon_rgba(size: u32) -> Vec<u8> {
    let mut buf = vec![0_u8; (size * size * 4) as usize];
    let s = size as f32;
    let half = s * 0.5;
    let corner = s * 0.22;
    let bg = [30.0_f32, 41.0, 59.0];
    let border = [51.0_f32, 65.0, 85.0];
    let cobalt = [59.0_f32, 130.0, 246.0];
    let cobalt_hi = [147.0_f32, 197.0, 253.0];
    let terra = [234.0_f32, 88.0, 12.0];
    let terra_hi = [253.0_f32, 186.0, 116.0];
    let fulcrum = [248.0_f32, 250.0, 252.0];

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            // Signed distance to rounded square badge
            let dx = (px - half).abs() - (half - corner - 1.5);
            let dy = (py - half).abs() - (half - corner - 1.5);
            let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - corner;

            if outside > 1.0 {
                continue;
            }
            let alpha = (1.0 - outside).clamp(0.0, 1.0);
            let mut col = bg;

            if outside > -2.0 {
                let b = ((outside + 2.0) / 2.0).clamp(0.0, 1.0);
                col = lerp_rgb(col, border, b * 0.9);
            }

            // Map pixel to 128x128 SVG coordinate space
            let u = (px / s) * 128.0;
            let v = (py / s) * 128.0;

            // Left cobalt pillar: (28..52, 44..98)
            if (28.0..=52.0).contains(&u) && (44.0..=98.0).contains(&v) {
                col = cobalt;
            }
            // Left upward chevron: (40,24) -> (54,38) -> (26,38)
            if point_in_triangle_dist([u, v], [40.0, 24.0], [54.0, 38.0], [26.0, 38.0]) < 1.0 {
                col = cobalt_hi;
            }
            // Center fulcrum line: (62..66, 24..104)
            if (62.0..=66.0).contains(&u) && (24.0..=104.0).contains(&v) {
                col = lerp_rgb(col, fulcrum, 0.28);
            }
            // Right terracotta pillar: (76..100, 30..98)
            if (76.0..=100.0).contains(&u) && (30.0..=98.0).contains(&v) {
                col = terra;
            }
            // Right accent dot: (88, 106), r=5
            if (u - 88.0).hypot(v - 106.0) <= 5.0 {
                col = terra_hi;
            }

            let idx = ((y * size + x) * 4) as usize;
            buf[idx] = col[0].round().clamp(0.0, 255.0) as u8;
            buf[idx + 1] = col[1].round().clamp(0.0, 255.0) as u8;
            buf[idx + 2] = col[2].round().clamp(0.0, 255.0) as u8;
            buf[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    buf
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 > 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let proj = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    (p[0] - proj[0]).hypot(p[1] - proj[1])
}

fn point_in_triangle_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    let d1 = dist_to_segment(p, a, b);
    let d2 = dist_to_segment(p, b, c);
    let d3 = dist_to_segment(p, c, a);
    let min_d = d1.min(d2).min(d3);
    let s1 = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let s2 = (c[0] - b[0]) * (p[1] - b[1]) - (c[1] - b[1]) * (p[0] - b[0]);
    let s3 = (a[0] - c[0]) * (p[1] - c[1]) - (a[1] - c[1]) * (p[0] - c[0]);
    let inside = (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0);
    if inside { -min_d } else { min_d }
}
