use agentcompgui::core::model::Agent;
use agentcompgui::core::plot3d::*;

const VP: (f32, f32) = (400.0, 300.0);

#[test]
fn origin_projects_to_centre() {
    let (p, _) = project(&Camera::default(), [0.0, 0.0, 0.0], VP);
    assert!((p[0] - 200.0).abs() < 1e-3 && (p[1] - 150.0).abs() < 1e-3);
}

#[test]
fn higher_z_is_higher_on_screen() {
    let cam = Camera::default();
    let (a, _) = project(&cam, [0.0, 0.0, 0.0], VP);
    let (b, _) = project(&cam, [0.0, 0.0, 1.0], VP);
    assert!(b[1] < a[1]);
}

#[test]
fn pitch_is_clamped() {
    let mut cam = Camera::default();
    cam.rotate(0.0, 10_000.0);
    assert_eq!(cam.pitch, 1.45);
    cam.rotate(0.0, -100_000.0);
    assert_eq!(cam.pitch, 0.05);
    cam.zoom_by(1.0e6);
    assert_eq!(cam.zoom, 4.0);
    cam.zoom_by(-1.0e6);
    assert_eq!(cam.zoom, 0.3);
}

fn bar(x: f32, y: f32, id: u32) -> Bar3 {
    Bar3 { x, y, segments: vec![(0.5, 0), (0.25, 1)], id: (Agent::Claude, id) }
}

#[test]
fn back_to_front_order() {
    let cam = Camera::default();
    let mut faces = bar_faces(&cam, &bar(0.0, 0.0, 0), VP);
    faces.extend(bar_faces(&cam, &bar(2.0, 1.2, 1), VP));
    assert_eq!(faces.len(), 10); // per bar: 2 segments x 2 sides + final top
    sort_back_to_front(&mut faces);
    assert!(faces.windows(2).all(|w| w[0].bar_depth >= w[1].bar_depth));
    assert!(faces.iter().all(|f| (0.6..=1.0).contains(&f.shade)));
}

#[test]
fn hit_test_finds_front_bar() {
    let cam = Camera { yaw: 0.0, pitch: 1.45, zoom: 1.0 };
    // Two bars on the same footprint; the taller one's top is nearer a downward camera.
    let near = Bar3 { x: 0.0, y: 0.0, segments: vec![(1.0, 0)], id: (Agent::Antigravity, 7) };
    let far = Bar3 { x: 0.0, y: 0.0, segments: vec![(0.2, 0)], id: (Agent::Claude, 9) };
    let mut faces = bar_faces(&cam, &near, VP);
    faces.extend(bar_faces(&cam, &far, VP));
    // top of the tall bar is nearer to a camera looking down
    let c = faces.iter().find(|f| f.id.1 == 7 && f.shade == 1.0).unwrap();
    let mid = [
        (c.pts[0][0] + c.pts[2][0]) / 2.0,
        (c.pts[0][1] + c.pts[2][1]) / 2.0,
    ];
    assert_eq!(hit_test(&faces, mid), Some((Agent::Antigravity, 7)));
    assert_eq!(hit_test(&faces, [-50.0, -50.0]), None);
}

#[test]
fn near_short_bar_paints_after_far_tall_bar() {
    let cam = Camera { yaw: -std::f32::consts::FRAC_PI_4, pitch: 0.5, zoom: 1.0 };
    let tall = Bar3 { x: 0.0, y: 0.0, segments: vec![(1.0, 0)], id: (Agent::Claude, 1) };
    let short = Bar3 { x: 1.0, y: 0.0, segments: vec![(0.1, 0)], id: (Agent::Claude, 2) };
    let (_, dt) = project(&cam, [0.0, 0.0, 0.0], VP);
    let (_, ds) = project(&cam, [1.0, 0.0, 0.0], VP);
    let (far, near) = if dt > ds { (1, 2) } else { (2, 1) };
    let mut faces = bar_faces(&cam, &tall, VP);
    faces.extend(bar_faces(&cam, &short, VP));
    sort_back_to_front(&mut faces);
    let last_far = faces.iter().rposition(|f| f.id.1 == far).unwrap();
    let first_near = faces.iter().position(|f| f.id.1 == near).unwrap();
    assert!(last_far < first_near);
}

#[test]
fn hit_test_rejects_degenerate_and_nonfinite() {
    let b = Bar3 { x: 0.0, y: 0.0, segments: vec![(1.0, 0)], id: (Agent::Claude, 1) };
    let faces = bar_faces(&Camera::default(), &b, (0.0, 0.0));
    assert_eq!(hit_test(&faces, [0.0, 0.0]), None);
    let nan = Bar3 { segments: vec![(f32::NAN, 0)], ..b.clone() };
    let faces = bar_faces(&Camera::default(), &nan, VP);
    assert_eq!(hit_test(&faces, [200.0, 150.0]), None);
    let mut inf = bar_faces(&Camera::default(), &b, VP);
    inf[0].pts[0][0] = f32::INFINITY;
    assert!(hit_test(&inf[..1], [200.0, 150.0]).is_none());
}

#[test]
fn sides_face_camera_all_quadrants() {
    for yaw in [-2.5f32, -0.6, 0.6, 2.5] {
        let cam = Camera { yaw, pitch: 0.5, zoom: 1.0 };
        let b = Bar3 { x: 1.0, y: 2.0, segments: vec![(1.0, 0)], id: (Agent::Claude, 1) };
        let (_, centre) = project(&cam, [1.0, 2.0, 1.25], VP);
        let sides: Vec<_> = bar_faces(&cam, &b, VP).into_iter().filter(|f| f.shade < 1.0).collect();
        assert_eq!(sides.len(), 2);
        assert!(sides.iter().all(|f| f.depth < centre), "yaw {yaw}");
    }
}

#[test]
fn larger_world_y_is_farther() {
    let cam = Camera::default();
    let (_, a) = project(&cam, [0.0, 0.0, 0.0], VP);
    let (_, b) = project(&cam, [0.0, 1.2, 0.0], VP);
    assert!(b > a);
}

#[test]
fn fit_transform_keeps_points_inside_rect() {
    let pts = [[-500.0, 20.0], [900.0, 700.0], [100.0, -300.0]];
    let (s, o) = fit_transform(&pts, 800.0, 420.0, 0.08);
    for p in pts {
        let (x, y) = (p[0] * s + o[0], p[1] * s + o[1]);
        assert!((0.0..=800.0).contains(&x) && (0.0..=420.0).contains(&y), "{x} {y}");
    }
    let (s, o) = fit_transform(&[], 800.0, 420.0, 0.08);
    assert_eq!((s, o), (1.0, [400.0, 210.0]));
}
