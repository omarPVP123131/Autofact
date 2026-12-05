//! No blocking network I/O on the rendering thread. Bounded channels and buffers.
use crate::protocol::{self, Packet, MAX_FRAME};
use std::{
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
pub struct Peer {
    tx: SyncSender<Packet>,
    rx: Receiver<Result<Packet, String>>,
    alive: Arc<AtomicBool>,
    counters: Arc<crate::metrics::Counters>,
    finishing: Arc<AtomicBool>,
}
impl Peer {
    pub fn connect(addr: SocketAddr) -> Self {
        Self::worker(move || TcpStream::connect_timeout(&addr, Duration::from_secs(2)))
    }
    pub fn accepted(stream: TcpStream) -> Self {
        Self::worker(move || Ok(stream))
    }
    fn worker(open: impl FnOnce() -> std::io::Result<TcpStream> + Send + 'static) -> Self {
        let (tx, outgoing) = mpsc::sync_channel::<Packet>(8);
        let (incoming, rx) = mpsc::sync_channel(8);
        let alive = Arc::new(AtomicBool::new(true));
        let flag = alive.clone();
        let counters = Arc::new(crate::metrics::Counters::default());
        let stats = counters.clone();
        let finishing = Arc::new(AtomicBool::new(false));
        let closing = finishing.clone();
        thread::spawn(move || {
            let result = (|| {
                let mut stream = open().map_err(|e| e.to_string())?;
                stream.set_nonblocking(true).map_err(|e| e.to_string())?;
                let _ = stream.set_nodelay(true);
                let (mut input, mut output) = (Vec::new(), Vec::new());
                let mut written = 0;
                let mut eof = false;
                let mut read_error = None;
                let mut draining: Option<Instant> = None;
                let mut seen = Instant::now();
                while flag.load(Ordering::Relaxed) {
                    if output.is_empty() {
                        match outgoing.try_recv() {
                            Ok(p) => {
                                let b = protocol::encode(&p)?;
                                output.extend((b.len() as u32).to_le_bytes());
                                output.extend(b)
                            }
                            Err(TryRecvError::Disconnected) => break,
                            Err(TryRecvError::Empty) if closing.load(Ordering::Relaxed) => {
                                if draining.is_none() {
                                    // Sending a final frame is not enough: dropping a TCP socket
                                    // with unread client bytes can reset it (notably Winsock).
                                    // FIN the write half, then drain until client EOF or 1s.
                                    stream
                                        .shutdown(Shutdown::Write)
                                        .map_err(|e| e.to_string())?;
                                    draining = Some(Instant::now());
                                }
                            }
                            _ => {}
                        }
                    }
                    if written < output.len() {
                        match stream.write(&output[written..]) {
                            Ok(0) => return Err("Conexión cerrada al enviar".into()),
                            Ok(n) => {
                                stats.tx.fetch_add(n as u64, Ordering::Relaxed);
                                written += n;
                                if written == output.len() {
                                    stats.sent.fetch_add(1, Ordering::Relaxed);
                                    stats.pending.fetch_sub(1, Ordering::Relaxed);
                                    output.clear();
                                    written = 0;
                                }
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                            Err(e) => return Err(e.to_string()),
                        }
                    }
                    let mut bytes = [0u8; 16384];
                    for _ in 0..if eof { 0 } else { 4 } {
                        match stream.read(&mut bytes) {
                            Ok(0) => {
                                eof = true;
                                break;
                            }
                            Ok(n) => {
                                stats.rx.fetch_add(n as u64, Ordering::Relaxed);
                                seen = Instant::now();
                                if input.len() + n > MAX_FRAME * 2 + 8 {
                                    return Err("Buffer LAN excedido".into());
                                }
                                input.extend(&bytes[..n])
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(e) => {
                                // Preserve complete frames preceding a reset in this read batch.
                                read_error = Some(e.to_string());
                                eof = true;
                                break;
                            }
                        }
                    }
                    if closing.load(Ordering::Relaxed) {
                        input.clear(); // Rejected peer: never decode/execute late commands.
                        if eof || draining.is_some_and(|t| t.elapsed() >= Duration::from_secs(1)) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    for _ in 0..16 {
                        if input.len() < 4 {
                            break;
                        }
                        let n = u32::from_le_bytes(input[..4].try_into().unwrap()) as usize;
                        if n == 0 || n > MAX_FRAME {
                            return Err("Trama LAN excedida".into());
                        }
                        if input.len() < n + 4 {
                            break;
                        }
                        let p = protocol::decode(&input[4..n + 4])?;
                        match incoming.try_send(Ok(p)) {
                            Ok(()) => {
                                stats.received.fetch_add(1, Ordering::Relaxed);
                                input.drain(..n + 4);
                            }
                            Err(mpsc::TrySendError::Full(_)) => break,
                            Err(_) => return Ok(()),
                        }
                    }
                    // EOF may arrive in the same read batch as the final complete frame.
                    // Drain that frame before reporting closure, including under channel pressure.
                    if eof
                        && (input.len() < 4
                            || u32::from_le_bytes(input[..4].try_into().unwrap()) as usize + 4
                                > input.len())
                    {
                        return Err(read_error.unwrap_or_else(|| "Conexión LAN cerrada".into()));
                    }
                    if seen.elapsed() > Duration::from_secs(6) {
                        return Err("Sin respuesta LAN durante 6 segundos".into());
                    }
                    thread::sleep(Duration::from_millis(2));
                }
                Ok::<_, String>(())
            })();
            if let Err(e) = result {
                let _ = incoming.try_send(Err(e));
            }
            flag.store(false, Ordering::Relaxed);
        });
        Self {
            tx,
            rx,
            alive,
            counters,
            finishing,
        }
    }
    pub fn send(&self, p: Packet) -> bool {
        if self.finishing.load(Ordering::Relaxed) {
            return false;
        }
        self.counters.pending.fetch_add(1, Ordering::Relaxed);
        match self.tx.try_send(p) {
            Ok(()) => true,
            Err(mpsc::TrySendError::Full(_)) => {
                self.counters.pending.fetch_sub(1, Ordering::Relaxed);
                self.counters.full.fetch_add(1, Ordering::Relaxed);
                false
            }
            Err(_) => {
                self.counters.pending.fetch_sub(1, Ordering::Relaxed);
                false
            }
        }
    }
    /// Graceful final frame; caller must retain Peer until alive=false or a deadline.
    pub fn finish(&self, p: Packet) -> bool {
        if !self.send(p) {
            return false;
        }
        self.finishing.store(true, Ordering::Relaxed);
        true
    }
    pub fn traffic(&self) -> crate::Traffic {
        self.counters.snapshot()
    }
    pub fn poll(&self) -> Option<Result<Packet, String>> {
        self.rx.try_recv().ok()
    }
    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    #[test]
    fn actual_tcp_framing_and_close() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = Peer::connect(listener.local_addr().unwrap());
        let (s, _) = listener.accept().unwrap();
        let b = Peer::accepted(s);
        assert!(a.send(Packet::Hello(1)));
        let start = Instant::now();
        loop {
            if let Some(v) = b.poll() {
                assert_eq!(v.unwrap(), Packet::Hello(1));
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::sleep(Duration::from_millis(2));
        }
        let size = (protocol::encode(&Packet::Hello(1)).unwrap().len() + 4) as u64;
        assert_eq!(b.traffic().rx, size);
        assert_eq!(b.traffic().received, 1);
        assert_eq!(a.traffic().tx, size);
        assert_eq!(a.traffic().sent, 1);
        drop(a);
    }
}

#[cfg(test)]
mod hostile_tests {
    use super::*;
    use std::net::TcpListener;
    #[test]
    fn oversized_length_disconnects_without_allocating_payload() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut raw = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (s, _) = l.accept().unwrap();
        let peer = Peer::accepted(s);
        raw.write_all(&u32::MAX.to_le_bytes()).unwrap();
        let start = Instant::now();
        while peer.alive() {
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::sleep(Duration::from_millis(2));
        }
        assert!(matches!(peer.poll(), Some(Err(_))));
    }
    #[test]
    fn fragmented_header_and_payload_are_reassembled() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut raw = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (s, _) = l.accept().unwrap();
        let peer = Peer::accepted(s);
        let b = protocol::encode(&Packet::Hello(1)).unwrap();
        let mut bytes = (b.len() as u32).to_le_bytes().to_vec();
        bytes.extend(b);
        for b in bytes {
            raw.write_all(&[b]).unwrap();
            thread::sleep(Duration::from_millis(2));
        }
        let start = Instant::now();
        loop {
            if let Some(p) = peer.poll() {
                assert_eq!(p.unwrap(), Packet::Hello(1));
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::sleep(Duration::from_millis(2));
        }
    }
}

#[cfg(test)]
mod eof_tests {
    use super::*;
    #[test]
    fn complete_final_error_survives_coalesced_tcp_eof() {
        for _ in 0..32 {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut raw = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (s, _) = listener.accept().unwrap();
            let body = protocol::encode(&Packet::Error("Fábrica supera límite".into())).unwrap();
            raw.write_all(&(body.len() as u32).to_le_bytes()).unwrap();
            raw.write_all(&body).unwrap();
            raw.shutdown(std::net::Shutdown::Both).unwrap();
            let peer = Peer::accepted(s);
            let t = Instant::now();
            loop {
                if let Some(result) = peer.poll() {
                    assert_eq!(
                        result.unwrap(),
                        Packet::Error("Fábrica supera límite".into())
                    );
                    break;
                }
                assert!(t.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

#[cfg(test)]
mod pressure_tests {
    use super::*;
    use std::net::TcpListener;
    #[test]
    fn unread_socket_keeps_pending_queue_bounded_and_send_nonblocking() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let peer = Peer::connect(listener.local_addr().unwrap());
        let (_unread, _) = listener.accept().unwrap();
        let packet = Packet::Error("x".repeat(320));
        let start = Instant::now();
        let mut saw_full = false;
        for _ in 0..10000 {
            if !peer.send(packet.clone()) {
                saw_full = true;
                break;
            }
            assert!(peer.traffic().pending <= 9);
        }
        assert!(saw_full);
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(peer.traffic().pending <= 9);
        assert!(peer.traffic().full > 0);
    }
}

#[cfg(test)]
#[path = "transport_close_tests.rs"]
mod close_tests;
