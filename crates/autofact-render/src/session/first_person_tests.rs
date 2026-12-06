use super::*;
#[test]
fn toggle_restores_local_view_and_preserves_world() {
    let mut s = Session::new(World::starter(), HudConfig::immersive(), 1280, 720);
    s.enable_3d_camera(1280, 720);
    s.cam.yaw = -0.7;
    s.target_yaw = -0.4;
    s.target_zoom = 2.1;
    let before = s.cam;
    let world = s.world.save_to_string();
    s.toggle_first_person(1280, 720);
    assert!(s.cam.first_person);
    s.player_x += 64.0;
    s.attach_first_person(1600, 900);
    let m = s.cam.matrices_3d(1024.0);
    assert!((m.eye_cells[0] - s.player_x / CELL as f32).abs() < 0.0001);
    s.orbit_camera(0.2, -10.0);
    assert!(s.target_pitch < 0.0);
    s.toggle_first_person(1600, 900);
    assert!(!s.cam.first_person);
    assert_eq!(s.cam.yaw, before.yaw);
    assert_eq!(s.cam.pitch, before.pitch);
    assert_eq!(s.cam.focus_world_px(), before.focus_world_px());
    assert_eq!(s.target_yaw, -0.4);
    assert_eq!(s.target_zoom, 2.1);
    assert_eq!(s.world.save_to_string(), world);
}
#[test]
fn overview_leaves_first_person_without_moving_engineer() {
    let mut s = Session::new(World::starter(), HudConfig::immersive(), 1280, 720);
    s.enable_3d_camera(1280, 720);
    s.toggle_first_person(1280, 720);
    let pos = (s.player_x, s.player_y);
    s.pan_to_cell(5.0, 4.0, 1280, 720);
    assert!(!s.cam.first_person);
    assert!(s.camera_return.is_none());
    assert_eq!(pos, (s.player_x, s.player_y));
}
struct NoStorage;
impl SaveStorage for NoStorage {
    fn save(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Err("empty".into())
    }
}
fn empty() -> Session {
    let mut w = World::new();
    w.procedural_planet = false;
    let mut s = Session::new(w, HudConfig::immersive(), 1280, 720);
    s.canvas_hotbar_enabled = false;
    s.paused = true;
    s.enable_3d_camera(1280, 720);
    s
}
#[test]
fn first_person_movement_uses_existing_yaw_axes_and_attachment_has_no_lag() {
    for yaw in [0.0, std::f32::consts::FRAC_PI_2, -0.8] {
        let mut a = empty();
        let mut b = empty();
        for s in [&mut a, &mut b] {
            s.cam.yaw = yaw;
            s.target_yaw = yaw;
        }
        b.toggle_first_person(1280, 720);
        let input = FrameInput {
            move_y: -1.0,
            ..Default::default()
        };
        a.update(0.1, 1280, 720, &input, &mut NoStorage);
        b.update(0.1, 1280, 720, &input, &mut NoStorage);
        assert_eq!((a.player_x, a.player_y), (b.player_x, b.player_y));
        let (x, y) = b.cam.focus_world_px();
        assert!((x - b.player_x).abs() < 0.001 && (y - b.player_y).abs() < 0.001);
    }
}
#[test]
fn held_pointer_cannot_place_or_demolish_through_camera_toggle() {
    let mut s = empty();
    s.tool = Tool::Build(BuildKind::Belt);
    let before = s.world.save_to_string();
    let mut input = FrameInput {
        toggle_first_person_pressed: true,
        left_down: true,
        left_pressed: true,
        mouse_pos: Some((640.0, 650.0)),
        ..Default::default()
    };
    s.update(0.0, 1280, 720, &input, &mut NoStorage);
    assert!(s.cam.first_person);
    assert_eq!(s.world.save_to_string(), before);
    input.toggle_first_person_pressed = false;
    input.left_pressed = false;
    for _ in 0..3 {
        s.update(0.0, 1280, 720, &input, &mut NoStorage);
    }
    assert_eq!(s.world.save_to_string(), before);
    s.update(0.0, 1280, 720, &FrameInput::default(), &mut NoStorage);
    assert!(!s.camera_pointer_blocked);
}
#[test]
fn sky_pointer_and_laser_are_noninteractive_zoom_and_pan_do_not_detach() {
    let mut s = empty();
    s.toggle_first_person(1280, 720);
    let zoom = s.cam.zoom;
    let before = s.world.save_to_string();
    let input = FrameInput {
        mouse_pos: Some((640.0, 100.0)),
        right_down: true,
        scroll_y: 10.0,
        laser_held: true,
        ..Default::default()
    };
    for _ in 0..3 {
        s.update(0.1, 1280, 720, &input, &mut NoStorage);
    }
    assert!(s.hover_cell.is_none());
    assert!(s.hover_world.is_none());
    assert!(s.laser_active_cell.is_none());
    assert_eq!(s.cam.zoom, zoom);
    assert_eq!(s.cam.focus_world_px(), (s.player_x, s.player_y));
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn scene_hides_only_local_body_but_keeps_remote_engineer_and_headlamp() {
    let mut s = empty();
    s.night_mode = true;
    let mut packet = Vec::new();
    s.pack_3d_scene(1024.0, &mut packet);
    assert_eq!(
        packet[SCENE3D_COUNTS_OFFSET + MeshId::EngTorsoHead as usize],
        1.0
    );
    s.toggle_first_person(1280, 720);
    s.pack_3d_scene(1024.0, &mut packet);
    for m in [
        MeshId::EngTorsoHead,
        MeshId::EngLeg,
        MeshId::EngArmL,
        MeshId::EngArmR,
    ] {
        assert_eq!(packet[SCENE3D_COUNTS_OFFSET + m as usize], 0.0);
    }
    assert_eq!(packet[98], s.cam.first_person_height);
    s.remote_engineer = Some([100.0, 100.0, 0.0, 0.0]);
    s.pack_3d_scene(1024.0, &mut packet);
    assert_eq!(
        packet[SCENE3D_COUNTS_OFFSET + MeshId::EngTorsoHead as usize],
        1.0
    );
    assert!(packet.iter().all(|v| v.is_finite()));
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn guest_camera_tracks_its_own_replica_without_issuing_commands() {
    let mut s = empty();
    s.lan_client = true;
    s.remote_engineer = Some([32.0, 32.0, 0.0, 0.0]);
    let input = FrameInput {
        toggle_first_person_pressed: true,
        ..Default::default()
    };
    s.update(0.0, 1280, 720, &input, &mut NoStorage);
    s.player_x = 800.0;
    s.player_y = 900.0;
    s.update(0.0, 1280, 720, &FrameInput::default(), &mut NoStorage);
    assert_eq!(s.cam.focus_world_px(), (800.0, 900.0));
    assert!(s.lan_commands.is_empty());
}
