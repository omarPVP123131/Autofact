use super::*;
use std::thread;
fn local() -> Session {
    Session::new(crate::World::new(), HudConfig::immersive(), 800, 600)
}
fn settle_failure(lan: &mut NativeLan, s: &mut Session) {
    let start = Instant::now();
    while lan.active() {
        assert!(start.elapsed() < Duration::from_secs(5), "{}", lan.status);
        lan.before_frame(s, 0.02);
        thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn failed_connect_retry_and_cancel_restore_current_local_session() {
    let mut s = local();
    s.player_x = 777.;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let mut lan = NativeLan::default();
    assert!(lan.retry(&mut s).is_err());
    let original = s.world.save_to_string();
    lan.join(&mut s, addr).unwrap();
    assert!(!lan.can_retry());
    // An abandoned queue belongs to this attempt only, never to a future connection.
    s.lan_commands
        .push(autofact_net::Command::Demolish { x: 10, y: 10 });
    settle_failure(&mut lan, &mut s);
    assert!(lan.can_retry());
    assert!(!s.lan_client);
    assert_eq!(s.world.save_to_string(), original);
    assert_eq!(s.player_x, 777.);
    assert!(s.lan_commands.is_empty());
    s.world.backpack.add(crate::ItemType::Plate, 42);
    let changed = s.world.save_to_string();
    lan.retry(&mut s).unwrap();
    lan.leave(&mut s); // cancellation while connecting must also be exact
    assert_eq!(s.world.save_to_string(), changed);
    assert_eq!(s.player_x, 777.);
    assert!(!s.lan_client);
    assert!(s.remote_engineer.is_none());
    assert!(lan.latency_ms.is_none());
}
#[test]
fn private_destination_validation_does_not_replace_session_or_retry_target() {
    let mut s = local();
    let before = s.world.save_to_string();
    let mut lan = NativeLan::default();
    for addr in ["8.8.8.8:45835", "0.0.0.0:1", "[::1]:45835", "127.0.0.1:0"] {
        assert!(lan.join(&mut s, addr.parse().unwrap()).is_err());
        assert!(!lan.active());
        assert!(!lan.can_retry());
    }
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn incompatible_handshake_restores_local_and_explains_version() {
    let mut s = local();
    let before = s.world.save_to_string();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut lan = NativeLan::default();
    lan.join(&mut s, listener.local_addr().unwrap()).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let fake_host = Peer::accepted(stream);
    assert!(fake_host.send(Packet::Hello(VERSION + 1)));
    settle_failure(&mut lan, &mut s);
    assert!(lan.status.contains("incompatible"));
    assert!(lan.can_retry());
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn latency_only_accepts_matching_outstanding_probe_and_resets() {
    let mut lan = NativeLan::default();
    lan.receive_probe(7);
    assert!(lan.latency_ms.is_none());
    lan.ping_wait = Some((8, Instant::now() - Duration::from_millis(12)));
    lan.receive_probe(7);
    assert!(lan.latency_ms.is_none());
    lan.receive_probe(8);
    assert!(lan.latency_ms.unwrap() >= 12);
    assert!(lan.ping_wait.is_none());
    lan.reset_probe();
    assert!(lan.latency_ms.is_none());
    lan.ping_wait = Some((9, Instant::now() - Duration::from_secs(4)));
    lan.latency_ms = Some(20);
    lan.send_probe();
    assert!(lan.latency_ms.is_none());
    assert!(lan.ping_wait.is_none());
}
