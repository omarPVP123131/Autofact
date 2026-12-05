use super::*;
use autofact_net::Command;
use std::{process::Command as Process, thread};
// Existence is the IPC commit marker: readers must never see a partial text record.
fn publish(dir: &std::path::Path, name: &str, bytes: impl AsRef<[u8]>) {
    let staged = dir.join(format!(".{name}.tmp"));
    std::fs::write(&staged, bytes).unwrap();
    std::fs::rename(staged, dir.join(name)).unwrap();
}
fn session() -> Session {
    let mut w = crate::World::new();
    w.procedural_planet = false;
    w.require_power = false;
    w.require_veins = false;
    Session::new(w, HudConfig::immersive(), 1100, 820)
}
fn step(lan: &mut NativeLan, s: &mut Session) {
    lan.before_frame(s, 0.02);
    lan.after_frame(s, &FrameInput::default());
    thread::sleep(Duration::from_millis(5));
}
fn wait(lan: &mut NativeLan, s: &mut Session, condition: impl Fn(&NativeLan, &Session) -> bool) {
    let start = Instant::now();
    while !condition(lan, s) {
        assert!(start.elapsed() < Duration::from_secs(5), "{}", lan.status);
        step(lan, s);
    }
}
#[test]
fn two_process_authoritative_coop_contract() {
    const ENV: &str = "AUTOFACT_LAN_CONTRACT_CHILD";
    if let Some(dir) = std::env::var_os(ENV) {
        let dir = std::path::PathBuf::from(dir);
        let mut s = session();
        s.paused = true;
        s.world.backpack.add(crate::ItemType::Circuit, 3);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let mut lan = NativeLan {
            listener: Some(listener),
            ..Default::default()
        };
        publish(&dir, "addr", addr.to_string());
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(12) {
            step(&mut lan, &mut s);
            if dir.join("done").exists() {
                assert!(s.world.belt_at(10, 10).is_some());
                assert!(s.remote_engineer.is_some());
                assert_eq!(s.player_x, 368.);
                publish(&dir, "host-final", s.world.save_to_string());
                return;
            }
        }
        panic!("Child host timed out");
    }
    let dir = std::env::temp_dir().join(format!(
        "autofact-lan-contract-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut child = Process::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "native_lan::tests::two_process_authoritative_coop_contract",
            "--nocapture",
        ])
        .env(ENV, &dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let start = Instant::now();
        while !dir.join("addr").exists() {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
        let addr = std::fs::read_to_string(dir.join("addr"))
            .unwrap()
            .parse()
            .unwrap();
        let mut s = session();
        let original = s.world.save_to_string();
        let mut lan = NativeLan::default();
        lan.join(&mut s, addr).unwrap();
        wait(&mut lan, &mut s, |l, s| {
            l.ready && s.remote_engineer.is_some()
        });
        assert!(s.lan_client);
        assert_ne!(s.player_x, s.remote_engineer.unwrap()[0]);
        s.lan_commands.push(Command::Build {
            kind: 1,
            x: 10,
            y: 10,
            dir: 1,
        });
        wait(&mut lan, &mut s, |_, s| s.world.belt_at(10, 10).is_some());
        let config = Command::Configure {
            kind: 1,
            x: 10,
            y: 10,
            setting: autofact_net::Setting::Direction,
            expected: 1,
            value: 0,
        };
        s.lan_commands.push(config);
        wait(&mut lan, &mut s, |_, s| {
            s.world
                .belt_at(10, 10)
                .and_then(|id| s.world.belts.get(id))
                .is_some_and(|b| b.dir == crate::Dir::North)
        });
        wait(&mut lan, &mut s, |l, _| l.latency_ms.is_some());
        wait(&mut lan, &mut s, |l, _| l.metrics.delta > 0);
        lan.replication.base = None; // inject an interrupted baseline, not a fake world
        wait(&mut lan, &mut s, |l, _| l.metrics.resync > 0);
        wait(&mut lan, &mut s, |l, _| l.replication.base.is_some());
        s.lan_commands.push(config); // stale, not a second relative rotation
        wait(&mut lan, &mut s, |_, s| s.status.contains("rechazada"));
        assert_eq!(
            s.world
                .belts
                .get(s.world.belt_at(10, 10).unwrap())
                .unwrap()
                .dir,
            crate::Dir::North
        );
        lan.leave(&mut s);
        assert_eq!(s.world.save_to_string(), original);
        assert!(lan.can_retry());
        assert!(s.lan_commands.is_empty());
        lan.retry(&mut s).unwrap();
        wait(&mut lan, &mut s, |l, s| {
            l.ready && s.remote_engineer.is_some()
        });
        let before = s.player_x;
        for _ in 0..30 {
            lan.before_frame(&mut s, 0.02);
            lan.last_send = Instant::now() - Duration::from_secs(1);
            lan.after_frame(
                &mut s,
                &FrameInput {
                    move_x: 1.,
                    ..Default::default()
                },
            );
            thread::sleep(Duration::from_millis(12));
        }
        wait(&mut lan, &mut s, |_, s| s.player_x > before + 2.);
        assert_eq!(s.remote_engineer.unwrap()[0], 368.);
        s.lan_commands.push(Command::Research {
            kind: 0,
            x: -4,
            y: 8,
            expected: 255,
            tech: 0,
        });
        wait(&mut lan, &mut s, |_, s| {
            s.world.research.active_tech == Some(autofact_core::TechId::ModularLabs)
        });
        s.lan_commands.push(Command::Machine {
            operation: 1,
            kind: 0,
            x: -4,
            y: 8,
        });
        wait(&mut lan, &mut s, |_, s| s.world.pod_lab.modules == 3);
        assert_eq!(s.world.research.progress[0], 0);
        publish(&dir, "done", b"done");
        let start = Instant::now();
        while !dir.join("host-final").exists() {
            assert!(start.elapsed() < Duration::from_secs(3));
            thread::sleep(Duration::from_millis(10));
        }
        let world = std::fs::read_to_string(dir.join("host-final")).unwrap();
        let mut expected = crate::World::new();
        expected.load_from_str(&world).unwrap();
        assert!(expected.belt_at(10, 10).is_some());
        lan.leave(&mut s);
        assert!(!s.lan_client);
        assert_eq!(s.world.save_to_string(), original);
    }));
    if result.is_err() {
        let _ = child.kill();
    }
    let out = child.wait_with_output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = result {
        eprintln!(
            "child: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        std::panic::resume_unwind(e)
    }
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
#[test]
fn malformed_snapshot_never_replaces_replica() {
    let mut s = session();
    let before = s.world.save_to_string();
    let mut lan = NativeLan {
        ready: true,
        ..Default::default()
    };
    assert!(lan
        .client_packet(
            &mut s,
            Packet::Snapshot {
                topology: 1,
                tick: 1,
                host: Pose::default(),
                guest: Pose::default(),
                paused: true,
                costs: true,
                world: "garbage\n".into()
            }
        )
        .is_ok());
    let start = Instant::now();
    loop {
        if lan.poll_replica(&mut s).is_err() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(before, s.world.save_to_string());
}
#[test]
fn guest_frame_never_ticks_or_saves() {
    struct NoDisk;
    impl crate::SaveStorage for NoDisk {
        fn save(&mut self, _: &str) -> Result<(), String> {
            panic!("guest save")
        }
        fn load(&mut self) -> Result<String, String> {
            panic!("guest load")
        }
    }
    let mut s = session();
    s.lan_client = true;
    let before = s.world.save_to_string();
    for _ in 0..10 {
        s.update(
            0.1,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                load_pressed: true,
                new_starter_pressed: true,
                toggle_mode_pressed: true,
                toggle_pause_pressed: true,
                collect_pressed: true,
                laser_held: true,
                reset_fuse_pressed: true,
                ..Default::default()
            },
            &mut NoDisk,
        );
    }
    assert_eq!(before, s.world.save_to_string());
    assert!(!s.paused);
}
#[test]
fn remote_engineer_is_render_only_and_adds_second_body() {
    let mut s = session();
    let before = s.world.save_to_string();
    let mut scene = Vec::new();
    s.pack_3d_scene(2048., &mut scene);
    let count = scene[crate::SCENE3D_COUNTS_OFFSET + crate::MeshId::EngTorsoHead as usize];
    s.remote_engineer = Some([400., 300., 0., 1.]);
    s.pack_3d_scene(2048., &mut scene);
    assert_eq!(
        scene[crate::SCENE3D_COUNTS_OFFSET + crate::MeshId::EngTorsoHead as usize],
        count + 1.
    );
    assert_eq!(before, s.world.save_to_string());
}

#[test]
fn ipc_publication_exposes_only_complete_records() {
    let dir = std::env::temp_dir().join(format!(
        "autofact-ipc-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let writer = dir.clone();
    let child = thread::spawn(move || {
        for n in 0..8 {
            publish(&writer, &format!("record-{n}"), vec![b'x'; 65536]);
        }
    });
    let started = Instant::now();
    for n in 0..8 {
        let p = dir.join(format!("record-{n}"));
        while !p.exists() {
            assert!(started.elapsed() < Duration::from_secs(5));
            thread::yield_now();
        }
        assert_eq!(std::fs::read(&p).unwrap(), vec![b'x'; 65536]);
    }
    child.join().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
