//! UDP discovery is opt-in. Reply address comes from the datagram source, not its text.
use crate::{DISCOVERY_PORT, VERSION};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    time::{Duration, Instant},
};
const QUERY: &[u8] = b"AUTOFACT-LAN-DISCOVER-1";
pub struct Advertiser {
    socket: UdpSocket,
    port: u16,
}
impl Advertiser {
    pub fn bind(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, port })
    }
    pub fn poll(&self) {
        let mut b = [0; 256];
        for _ in 0..16 {
            match self.socket.recv_from(&mut b) {
                Ok((n, peer)) if &b[..n] == QUERY && crate::local_address(peer.ip()) => {
                    let _ = self.socket.send_to(
                        format!("AUTOFACT-LAN {VERSION} {}", self.port).as_bytes(),
                        peer,
                    );
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    }
}
#[derive(Clone, Debug)]
pub struct Found {
    pub addr: SocketAddr,
    pub seen: Instant,
}
pub struct Scanner {
    socket: UdpSocket,
    pub found: Vec<Found>,
    started: Instant,
    sent: Instant,
}
impl Scanner {
    pub fn start() -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_broadcast(true)?;
        socket.set_nonblocking(true)?;
        socket.send_to(QUERY, (Ipv4Addr::BROADCAST, DISCOVERY_PORT))?;
        Ok(Self {
            socket,
            found: vec![],
            started: Instant::now(),
            sent: Instant::now(),
        })
    }
    pub fn poll(&mut self) {
        if self.started.elapsed() < Duration::from_secs(5)
            && self.sent.elapsed() > Duration::from_secs(1)
        {
            let _ = self
                .socket
                .send_to(QUERY, (Ipv4Addr::BROADCAST, DISCOVERY_PORT));
            self.sent = Instant::now();
        }
        self.found
            .retain(|f| f.seen.elapsed() < Duration::from_secs(15));
        let mut b = [0; 256];
        for _ in 0..16 {
            match self.socket.recv_from(&mut b) {
                Ok((n, peer)) => {
                    if let Some(addr) = parse(&b[..n], peer) {
                        if let Some(f) = self.found.iter_mut().find(|f| f.addr == addr) {
                            f.seen = Instant::now()
                        } else if self.found.len() < 16 {
                            self.found.push(Found {
                                addr,
                                seen: Instant::now(),
                            })
                        }
                    }
                }
                Err(_) => break,
            }
        }
        self.found.sort_by_key(|f| f.addr);
    }
}
pub fn parse(bytes: &[u8], peer: SocketAddr) -> Option<SocketAddr> {
    if !crate::local_address(peer.ip()) {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut p = text.split_whitespace();
    if p.next()? != "AUTOFACT-LAN" || p.next()?.parse::<u16>().ok()? != VERSION {
        return None;
    }
    let port = p.next()?.parse::<u16>().ok()?;
    if port == 0 || p.next().is_some() {
        return None;
    }
    Some(SocketAddr::new(peer.ip(), port))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_uses_source_ip_and_rejects_bad_versions() {
        let a = "10.0.0.2:999".parse().unwrap();
        assert_eq!(
            parse(format!("AUTOFACT-LAN {VERSION} 45835").as_bytes(), a)
                .unwrap()
                .to_string(),
            "10.0.0.2:45835"
        );
        for b in [
            b"AUTOFACT-LAN 1 45835".as_slice(),
            b"AUTOFACT-LAN 2 0",
            b"AUTOFACT-LAN 2 45835 injected",
        ] {
            assert!(parse(b, a).is_none())
        }
    }
}
