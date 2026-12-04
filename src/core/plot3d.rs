//! Pure 3D projection math for the Analytics bar chart (no egui types).
//!
//! World: x = prompt index, y = agent row, z = tokens (up). Orthographic
//! camera; screen y grows downward; larger `depth` = farther from the viewer.

use crate::core::model::Agent;

/// Bar footprint half-width in world units (footprint is 0.6 x 0.6).
const HALF: f32 = 0.3;
/// World height of a normalised height of 1.0.
const HEIGHT_SCALE: f32 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera { yaw: -0.6, pitch: 0.5, zoom: 1.0 }
    }
}

impl Camera {
    /// Drag by `dx`/`dy` pixels (0.01 rad per px); pitch is clamped.
    pub fn rotate(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(0.05, 1.45);
    }

    /// Scroll-wheel zoom (exponential); zoom is clamped.
    pub fn zoom_by(&mut self, scroll: f32) {
        self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(0.3, 4.0);
    }
}

/// Project a world point to (screen position, depth).
pub fn project(cam: &Camera, p: [f32; 3], viewport: (f32, f32)) -> ([f32; 2], f32) {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.pitch.sin_cos();
    let xr = p[0] * cy - p[1] * sy;
    let yr = p[0] * sy + p[1] * cy;
    let up = p[2] * cp + yr * sp;
    let depth = yr * cp - p[2] * sp;
    let scale = cam.zoom * viewport.0.min(viewport.1) / 3.0;
    (
        [viewport.0 / 2.0 + xr * scale, viewport.1 / 2.0 - up * scale],
        depth,
    )
}

#[derive(Debug, Clone)]
pub struct Bar3 {
    pub x: f32,
    pub y: f32,
    /// (height 0..1 of the global max, segment kind), stacked bottom to top.
    pub segments: Vec<(f32, u8)>,
    pub id: (Agent, u32),
}

#[derive(Debug, Clone)]
pub struct Face {
    pub pts: [[f32; 2]; 4],
    pub depth: f32,
    pub shade: f32,
    /// Depth of the bar's footprint centre at z=0 (primary sort key).
    pub bar_depth: f32,
    /// Paint order within a bar: lower segments first, sides before top.
    pub layer: u32,
    pub kind: u8,
    pub id: (Agent, u32),
}

/// Top face plus the two side faces turned towards the camera, per segment.
pub fn bar_faces(cam: &Camera, bar: &Bar3, viewport: (f32, f32)) -> Vec<Face> {
    let (sy, cy) = cam.yaw.sin_cos();
    let cp = cam.pitch.cos();
    // Depth component of a horizontal normal after rotation; < 0 faces the viewer.
    let facing = |nx: f32, ny: f32| (nx * sy + ny * cy) * cp;
    let sx = if facing(1.0, 0.0) < 0.0 { 1.0 } else { -1.0 };
    let sy_dir = if facing(0.0, 1.0) < 0.0 { 1.0 } else { -1.0 };

    let bar_depth = project(cam, [bar.x, bar.y, 0.0], viewport).1;
    let last = bar.segments.iter().rposition(|s| s.0 > 0.0);
    let mut faces = Vec::new();
    let mut z0 = 0.0_f32;
    for (seg, &(h, kind)) in bar.segments.iter().enumerate() {
        if h <= 0.0 {
            continue;
        }
        let z1 = z0 + h * HEIGHT_SCALE;
        let corner = |dx: f32, dy: f32, z: f32| [bar.x + dx * HALF, bar.y + dy * HALF, z];
        let quads: [([[f32; 3]; 4], f32); 3] = [
            (
                [corner(-1.0, -1.0, z1), corner(1.0, -1.0, z1), corner(1.0, 1.0, z1), corner(-1.0, 1.0, z1)],
                1.0,
            ),
            (
                [corner(sx, -1.0, z0), corner(sx, 1.0, z0), corner(sx, 1.0, z1), corner(sx, -1.0, z1)],
                0.8,
            ),
            (
                [corner(-1.0, sy_dir, z0), corner(1.0, sy_dir, z0), corner(1.0, sy_dir, z1), corner(-1.0, sy_dir, z1)],
                0.65,
            ),
        ];
        for (qi, (corners, shade)) in quads.into_iter().enumerate() {
            // Tops of non-final segments are hidden by the segment above.
            if qi == 0 && Some(seg) != last {
                continue;
            }
            let mut pts = [[0.0; 2]; 4];
            let mut depth = 0.0;
            for (i, c) in corners.iter().enumerate() {
                let (p, d) = project(cam, *c, viewport);
                pts[i] = p;
                depth += d / 4.0;
            }
            faces.push(Face { pts, depth, shade, bar_depth, layer: seg as u32 * 2 + (qi == 0) as u32, kind, id: bar.id });
        }
        z0 = z1;
    }
    faces
}

/// Far bars first (by footprint-centre depth), then within a bar lower
/// segments first and sides before top, so nearer geometry paints over.
pub fn sort_back_to_front(faces: &mut [Face]) {
    faces.sort_by(|a, b| {
        b.bar_depth
            .total_cmp(&a.bar_depth)
            .then(a.layer.cmp(&b.layer))
    });
}

fn contains(pts: &[[f32; 2]; 4], p: [f32; 2]) -> bool {
    if pts.iter().flatten().any(|v| !v.is_finite()) || !p[0].is_finite() || !p[1].is_finite() {
        return false;
    }
    let mut area2 = 0.0;
    for i in 0..4 {
        let (a, b) = (pts[i], pts[(i + 1) % 4]);
        area2 += a[0] * b[1] - b[0] * a[1];
    }
    if (area2 / 2.0).abs() < 1e-3 {
        return false;
    }
    let (mut pos, mut neg) = (false, false);
    for i in 0..4 {
        let a = pts[i];
        let b = pts[(i + 1) % 4];
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        pos |= cross > 0.0;
        neg |= cross < 0.0;
    }
    !(pos && neg)
}

/// Nearest (smallest depth) face containing `pt`.
pub fn hit_test(faces: &[Face], pt: [f32; 2]) -> Option<(Agent, u32)> {
    faces
        .iter()
        .filter(|f| contains(&f.pts, pt))
        .min_by(|a, b| a.depth.total_cmp(&b.depth))
        .map(|f| f.id)
}

/// Uniform scale and offset (`screen = p * scale + offset`) that fit the
/// bounding box of `points` inside a `rect_w` x `rect_h` rect with `pad`
/// (fraction of each side) of padding. Empty input gives the identity-centred fit.
pub fn fit_transform(points: &[[f32; 2]], rect_w: f32, rect_h: f32, pad: f32) -> (f32, [f32; 2]) {
    let pts: Vec<&[f32; 2]> = points.iter().filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
    if pts.is_empty() {
        return (1.0, [rect_w / 2.0, rect_h / 2.0]);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    let (bw, bh) = ((x1 - x0).max(1e-3), (y1 - y0).max(1e-3));
    let scale = ((rect_w * (1.0 - 2.0 * pad)) / bw).min((rect_h * (1.0 - 2.0 * pad)) / bh);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    (scale, [rect_w / 2.0 - cx * scale, rect_h / 2.0 - cy * scale])
}
