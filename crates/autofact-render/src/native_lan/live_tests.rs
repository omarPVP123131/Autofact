use super::*;
use crate::{SolarMode, World, CELL};
fn session() -> Session {
    let mut w = World::new();
    w.procedural_planet = false;
    let mut s = Session::new(w, HudConfig::immersive(), 800, 600);
    s.paused = true;
    s
}
fn connected() -> (NativeLan, std::net::TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = Peer::connect(listener.local_addr().unwrap());
    let (socket, _) = listener.accept().unwrap();
    (
        NativeLan {
            peer: Some(peer),
            frame_dt: STEP,
            ..Default::default()
        },
        socket,
    )
}
fn live(s: &Session, frame: u64, ack: u64) -> LiveState {
    LiveState {
        frame,
        move_ack: ack,
        host: Pose {
            x: 32.0,
            y: 32.0,
            ..Default::default()
        },
        guest: pose(s),
        velocity: [s.player_vx, s.player_vy],
        solar_mode: 2,
        solar_phase: 0.9,
        sim_time: 52.0,
        paused: true,
    }
}
#[test]
fn input_moves_locally_without_waiting_for_host_or_mutating_factory() {
    let (mut l, _socket) = connected();
    let mut s = session();
    s.world.procedural_planet = true; // Prediction must not generate/explore chunks.
    let before = s.world.save_to_string();
    let x = s.player_x;
    s.remote_engineer = Some([32.0, 32.0, 0.0, 0.0]);
    l.live.initialized = true;
    l.predict_and_send(
        &mut s,
        &FrameInput {
            move_x: 1.0,
            ..Default::default()
        },
    );
    assert!(s.player_x > x);
    assert_eq!(l.live.pending.len(), 1);
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn ack_reconciles_velocity_then_replays_only_unacknowledged_inputs() {
    let (mut l, _socket) = connected();
    let mut s = session();
    let mut authority = session();
    s.remote_engineer = Some([32.0, 32.0, 0.0, 0.0]);
    l.live.initialized = true;
    let i = FrameInput {
        move_x: 1.0,
        ..Default::default()
    };
    l.predict_and_send(&mut s, &i);
    l.predict_and_send(&mut s, &i);
    let predicted = (s.player_x, s.player_y, s.player_vx);
    authority.integrate_engineer(STEP, &i, true);
    authority.animate_engineer(STEP, false);
    l.receive_live(&mut s, live(&authority, 1, 1)).unwrap();
    assert_eq!(l.live.pending.len(), 1);
    assert_eq!((s.player_x, s.player_y, s.player_vx), predicted);
    assert_eq!(s.solar_mode, SolarMode::FixedNight);
    assert!(s.night_mode);
    let before = s.player_x;
    // A stale publication cannot rewind actor/clock/ack.
    l.receive_live(&mut s, live(&session(), 1, 0)).unwrap();
    assert_eq!(s.player_x, before);
    assert!(l.receive_live(&mut s, live(&authority, 2, 999)).is_err());
}
#[test]
fn clock_and_actor_continue_without_waiting_for_world_decoder() {
    let mut l = NativeLan::default();
    let mut s = session();
    l.seq = 4;
    let mut state = live(&s, 1, 4);
    state.guest.x += 80.0;
    l.receive_live(&mut s, state).unwrap();
    assert_eq!(s.player_x, state.guest.x);
    assert_eq!(s.sim_time, 52.0);
    assert_eq!(s.solar_phase, 0.9);
    assert_eq!(s.solar_mode, SolarMode::FixedNight);
    // No replica decoder exists or has been polled.
    assert_eq!(l.tick, 0);
}
#[test]
fn initial_recovery_defers_live_until_verified_world_is_installed() {
    let mut l = NativeLan::default();
    let mut s = session();
    l.replication.begin_recovery();
    let mut state = live(&s, 1, 0);
    state.guest.x = 1200.0;
    let x = s.player_x;
    l.receive_live(&mut s, state).unwrap();
    assert_eq!(s.player_x, x);
    assert!(!l.live.initialized);
    l.replication.waiting = false;
    l.apply_live(&mut s);
    assert_eq!(s.player_x, 1200.0);
    assert!(l.live.initialized);
}
#[test]
fn host_budget_prevents_a_burst_from_accelerating_time_and_queues_are_bounded() {
    let mut l = NativeLan::default();
    let mut s = session();
    let g = session();
    let start = g.player_x;
    l.guest = Some(Box::new(g));
    for seq in 1..=HISTORY as u64 {
        l.queue_move(seq, 1.0, 0.0).unwrap();
    }
    assert!(l.queue_move(HISTORY as u64 + 1, 1.0, 0.0).is_err());
    l.simulate_guest(&mut s, 0.02);
    assert_eq!(l.live.move_ack, 1);
    assert_eq!(l.live.host_queue.len(), HISTORY - 1);
    let g = l.guest.as_ref().unwrap();
    assert!(g.player_x > start && g.player_x - start < crate::PLAYER_SPEED * 0.03);
    l.simulate_guest(&mut s, 0.0);
    assert_eq!(l.live.move_ack, 1);
}
#[test]
fn reconciliation_replays_shared_collision_rules_and_never_ticks_machines() {
    let (mut l, _socket) = connected();
    let mut s = session();
    s.world.spawn_smelter(12, 9, crate::Dir::East, 1.0);
    s.remote_engineer = Some([32.0, 32.0, 0.0, 0.0]);
    l.live.initialized = true;
    let before = s.world.save_to_string();
    // Stay within outgoing queue capacity while exercising prediction against a solid structure.
    s.player_x = 12.0 * CELL as f32 - 5.0;
    s.player_y = 9.5 * CELL as f32;
    for _ in 0..5 {
        l.predict_and_send(
            &mut s,
            &FrameInput {
                move_x: 1.0,
                ..Default::default()
            },
        );
    }
    assert!(s.player_x < 12.0 * CELL as f32);
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn prediction_history_stays_bounded_when_acknowledgements_stop() {
    let (mut l, _socket) = connected();
    let mut s = session();
    s.remote_engineer = Some([32.0, 32.0, 0.0, 0.0]);
    l.live.initialized = true;
    let before = s.world.save_to_string();
    for _ in 0..100 {
        l.predict_and_send(
            &mut s,
            &FrameInput {
                move_y: -1.0,
                ..Default::default()
            },
        );
        std::thread::sleep(Duration::from_millis(3));
    }
    assert_eq!(l.live.pending.len(), HISTORY);
    assert_eq!(l.seq, HISTORY as u64);
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn corrected_camera_relative_inputs_are_not_rotated_twice_on_replay() {
    let (mut l, _socket) = connected();
    let mut s = session();
    let mut authority = session();
    s.enable_3d_camera(800, 600);
    s.cam.yaw = std::f32::consts::FRAC_PI_2;
    s.remote_engineer = Some([32.0, 32.0, 0.0, 0.0]);
    l.live.initialized = true;
    l.predict_and_send(
        &mut s,
        &FrameInput {
            move_x: 1.0,
            ..Default::default()
        },
    );
    let m = *l.live.pending.front().unwrap();
    assert!(m.y > 0.99 && m.x.abs() < 0.001);
    authority.integrate_engineer(STEP, &input(m), true);
    authority.animate_engineer(STEP, false);
    let before = (s.player_x, s.player_y, s.player_vx, s.player_vy);
    l.receive_live(&mut s, live(&authority, 1, m.seq)).unwrap();
    assert_eq!(before, (s.player_x, s.player_y, s.player_vx, s.player_vy));
}
#[test]
fn a_slow_host_drains_elapsed_input_time_instead_of_accumulating_permanent_delay() {
    let mut l = NativeLan::default();
    let mut s = session();
    l.guest = Some(Box::new(session()));
    for frame in 0..10 {
        for tick in 1..=10 {
            l.queue_move(frame * 10 + tick, 0.0, 0.0).unwrap();
        }
        l.simulate_guest(&mut s, 0.2); // 5 FPS host, 50 input samples/second.
        assert_eq!(
            l.live.move_ack,
            (frame + 1) * 10,
            "backlog at host frame {frame}"
        );
        assert!(l.live.host_queue.is_empty());
    }
}
