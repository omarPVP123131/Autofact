//! Actual TCP regression for half-close with unread client traffic.
use super::*;
use std::net::{Shutdown, TcpListener};

#[test]
fn finish_half_closes_then_drains_client_until_eof() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut raw = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    raw.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let peer = Peer::accepted(stream);
    // Queued client traffic must not prevent delivery of the final rejection.
    let final_packet = Packet::Error("Fábrica supera el máximo".into());
    assert!(peer.finish(final_packet.clone()));
    let hello = protocol::encode(&Packet::Hello(1)).unwrap();
    raw.write_all(&(hello.len() as u32).to_le_bytes()).unwrap();
    raw.write_all(&hello).unwrap();
    let mut data = Vec::new();
    raw.read_to_end(&mut data).unwrap(); // EOF must be FIN, not a reset.
    assert!(data.len() >= 4);
    let len = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    assert_eq!(data.len(), len + 4);
    assert_eq!(protocol::decode(&data[4..]).unwrap(), final_packet);
    assert!(
        peer.alive(),
        "A graceful FIN must retain the read half until client EOF"
    );
    assert!(!peer.send(Packet::Hello(1)), "finish forbids later sends");
    raw.write_all(&[0x55; 64]).unwrap(); // Invalid late bytes must be drained, not parsed.
    raw.shutdown(Shutdown::Write).unwrap();
    let start = Instant::now();
    while peer.alive() {
        assert!(start.elapsed() < Duration::from_secs(2));
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn graceful_drain_is_bounded_when_client_never_half_closes() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut raw = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    raw.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let peer = Peer::accepted(stream);
    assert!(peer.finish(Packet::Error("Fin".into())));
    let mut bytes = Vec::new();
    raw.read_to_end(&mut bytes).unwrap();
    let start = Instant::now();
    while peer.alive() {
        assert!(start.elapsed() < Duration::from_secs(2));
        thread::sleep(Duration::from_millis(2));
    }
}
