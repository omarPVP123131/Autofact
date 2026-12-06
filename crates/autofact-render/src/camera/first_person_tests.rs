use super::*;
fn camera(pitch: f32) -> Camera {
    let mut c = Camera::new(0.0, 0.0, 1.68);
    c.enable_orbit_3d(1280.0, 720.0);
    c.first_person = true;
    c.pitch = pitch;
    c.center_on(320.0, 640.0, 1280.0, 720.0);
    c
}
#[test]
fn horizon_upwards_and_out_of_reach_are_not_ground_targets() {
    for pitch in [-1.2, -0.5, 0.0, 0.01] {
        assert!(camera(pitch).ground_hit(640.0, 360.0).is_none());
    }
    let c = camera(0.6);
    assert!(c.ground_hit(f32::NAN, 360.0).is_none());
    assert!(c.ground_hit(640.0, 0.0).is_none());
    assert!(c.ground_hit(640.0, 360.0).is_some());
}
#[test]
fn ground_pick_projection_and_gpu_matrix_agree() {
    for pitch in [0.25, 0.6, 1.3] {
        for yaw in [-2.5, 0.0, 0.8, 3.0] {
            let mut c = camera(pitch);
            c.yaw = yaw;
            for (sx, sy) in [(640.0, 360.0), (320.0, 600.0), (960.0, 650.0)] {
                let (x, y) = c.ground_hit(sx, sy).unwrap();
                let (rx, ry) = c.world_to_screen(x, y);
                assert!((rx - sx).abs() < 0.01 && (ry - sy).abs() < 0.01);
                let m = c.matrices_3d(1024.0);
                let v = [x / 32.0, y / 32.0, 0.0, 1.0];
                let clip: Vec<f32> = (0..4)
                    .map(|r| (0..4).map(|col| m.view_proj[col * 4 + r] * v[col]).sum())
                    .collect();
                let mx = (clip[0] / clip[3] * 0.5 + 0.5) * 1280.0;
                let my = (0.5 - clip[1] / clip[3] * 0.5) * 720.0;
                assert!((mx - sx).abs() < 0.02 && (my - sy).abs() < 0.02);
                assert!(clip[2] / clip[3] > -1.0 && clip[2] / clip[3] < 1.0);
            }
        }
    }
}
#[test]
fn eye_height_and_near_plane_work_at_engineer_scale() {
    let c = camera(0.0);
    let m = c.matrices_3d(1024.0);
    assert!((m.eye_cells[0] - 10.0).abs() < 0.00001);
    assert!((m.eye_cells[1] - 20.0).abs() < 0.00001);
    assert_eq!(m.eye_cells[2], 1.08);
    let p = c.world3_to_screen(320.0, 608.0, 1.08 * 32.0);
    assert!(p.0.is_finite() && p.1.is_finite());
    let behind = c.world3_to_screen(320.0, 672.0, 1.08 * 32.0);
    assert!(!behind.0.is_finite());
}
