//! No blocking network I/O on the rendering thread. Bounded channels and buffers.
use crate::protocol::{self, Packet, MAX_FRAME};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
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
        thread::spawn(move || {
            let result = (|| {
                let mut stream = open().map_err(|e| e.to_string())?;
                stream.set_nonblocking(true).map_err(|e| e.to_string())?;
                let _ = stream.set_nodelay(true);
                let (mut input, mut output) = (Vec::new(), Vec::new());
                let mut written = 0;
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
                            _ => {}
                        }
                    }
                    if written < output.len() {
                        match stream.write(&output[written..]) {
                            Ok(0) => return Err("Conexión cerrada al enviar".into()),
                            Ok(n) => {
                                written += n;
                                if written == output.len() {
                                    output.clear();
                                    written = 0;
                                }
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                            Err(e) => return Err(e.to_string()),
                        }
                    }
                    let mut bytes = [0u8; 16384];
                    for _ in 0..4 {
                        match stream.read(&mut bytes) {
                            Ok(0) => return Err("Conexión LAN cerrada".into()),
                            Ok(n) => {
                                seen = Instant::now();
                                if input.len() + n > MAX_FRAME * 2 + 8 {
                                    return Err("Buffer LAN excedido".into());
                                }
                                input.extend(&bytes[..n])
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(e) => return Err(e.to_string()),
                        }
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
                                input.drain(..n + 4);
                            }
                            Err(mpsc::TrySendError::Full(_)) => break,
                            Err(_) => return Ok(()),
                        }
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
        Self { tx, rx, alive }
    }
    pub fn send(&self, p: Packet) -> bool {
        self.tx.try_send(p).is_ok()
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
