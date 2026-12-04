//! egui widget painting the Task 10 3D bar chart: drag rotates, scroll zooms, hover explains.

use super::theme::{muted_ink, paper_surface, stone_border, warm_ink};
use crate::core::model::Agent;
use crate::core::plot3d::{bar_faces, fit_transform, hit_test, project, sort_back_to_front, Bar3, Camera};
use eframe::egui::{self, Color32, Pos2, Sense, Shape, Stroke};

/// Fixed segment colours (cached input, fresh input, output, subagent, missing = grey, context used), tuned for the Cream / Paper theme.
pub fn kind_color(kind: u8) -> Color32 {
    match kind {
        0 => Color32::from_rgb(56, 114, 204),  // cached input: cobalt
        1 => Color32::from_rgb(214, 122, 52),  // fresh input: warm terracotta-amber
        2 => Color32::from_rgb(48, 152, 96),   // output: sage-emerald
        3 => Color32::from_rgb(156, 82, 168),  // subagent: plum
        4 => Color32::from_rgb(148, 140, 128), // missing: warm stone
        _ => Color32::from_rgb(42, 150, 168),  // context used: deep teal
    }
}

fn shaded(c: Color32, k: f32) -> Color32 {
    let f = |v: u8| (v as f32 * k).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

pub fn plot3d_widget(
    ui: &mut egui::Ui,
    cam: &mut Camera,
    bars: &[Bar3],
    tooltip: impl Fn((Agent, u32)) -> String,
) {
    let size = egui::vec2(ui.available_width().max(100.0), 420.0);
    let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, 8.0, paper_surface());
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, stone_border()), egui::StrokeKind::Inside);
    if bars.is_empty() {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Nothing to draw", egui::FontId::proportional(14.0), muted_ink());
        return;
    }
    if resp.dragged() {
        let d = resp.drag_delta();
        cam.rotate(d.x, d.y);
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            cam.zoom_by(scroll);
        }
    }

    // Project at zoom 1, fit everything (bars + label anchors) into the rect,
    // then apply the camera zoom about the rect centre. Drawing and hit-testing share this.
    let (minx, maxx) = bars.iter().fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.x), a.1.max(b.x)));
    let (miny, maxy) = bars.iter().fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b.y), a.1.max(b.y)));
    let (cx, cy) = ((minx + maxx) / 2.0, (miny + maxy) / 2.0);
    let (w, h) = (rect.width(), rect.height());
    let cam1 = Camera { zoom: 1.0, ..*cam };
    let centred: Vec<Bar3> = bars
        .iter()
        .map(|b| Bar3 { x: b.x - cx, y: b.y - cy, segments: b.segments.clone(), id: b.id })
        .collect();
    let mut faces: Vec<_> = centred.iter().flat_map(|b| bar_faces(&cam1, b, (w, h))).collect();

    let mut xs: Vec<(f32, u32)> = bars.iter().map(|b| (b.x, b.id.1)).collect();
    xs.sort_by(|a, b| a.0.total_cmp(&b.0));
    xs.dedup_by(|a, b| a.0 == b.0);
    let mut ys: Vec<(f32, Agent)> = bars.iter().map(|b| (b.y, b.id.0)).collect();
    ys.sort_by(|a, b| a.0.total_cmp(&b.0));
    ys.dedup_by(|a, b| a.0 == b.0);
    let mut labels: Vec<([f32; 2], String)> = Vec::new();
    for (x, no) in &xs {
        let (p, _) = project(&cam1, [x - cx, miny - cy - 0.9, 0.0], (w, h));
        labels.push((p, if *no == 0 { "session total".to_string() } else { no.to_string() }));
    }
    for (y, agent) in &ys {
        let (p, _) = project(&cam1, [minx - cx - 0.9, y - cy, 0.0], (w, h));
        labels.push((p, agent.label().to_string()));
    }
    let all: Vec<[f32; 2]> = faces.iter().flat_map(|f| f.pts).chain(labels.iter().map(|l| l.0)).collect();
    // Extra pad leaves room for the label text around the anchors.
    let (scale, off) = fit_transform(&all, w, h, 0.08);
    let to_abs = |p: [f32; 2]| {
        let q = [p[0] * scale + off[0], p[1] * scale + off[1]];
        Pos2::new(
            rect.center().x + (q[0] - w / 2.0) * cam.zoom,
            rect.center().y + (q[1] - h / 2.0) * cam.zoom,
        )
    };
    for f in faces.iter_mut() {
        for p in f.pts.iter_mut() {
            let a = to_abs(*p);
            *p = [a.x, a.y];
        }
    }
    sort_back_to_front(&mut faces);
    let painter = painter.with_clip_rect(rect);
    for f in &faces {
        painter.add(Shape::convex_polygon(
            f.pts.iter().map(|&p| Pos2::new(p[0], p[1])).collect(),
            shaded(kind_color(f.kind), f.shade),
            Stroke::new(0.5, Color32::from_black_alpha(120)),
        ));
    }
    let text_col = warm_ink();
    let font = egui::FontId::proportional(12.0);
    for (p, text) in labels {
        painter.text(to_abs(p), egui::Align2::CENTER_CENTER, text, font.clone(), text_col);
    }

    // Hover: skip when the plot is too small to hit-test or while dragging.
    if rect.width() < 2.0 || rect.height() < 2.0 || resp.dragged() {
        return;
    }
    if let Some(pos) = resp.hover_pos() {
        if let Some(id) = hit_test(&faces, [pos.x, pos.y]) {
            resp.on_hover_text(tooltip(id));
        }
    }
}
