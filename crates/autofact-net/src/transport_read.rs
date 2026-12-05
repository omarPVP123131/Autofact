//! Bounded nonblocking read batch: terminal errors must not erase earlier bytes.
use super::*;
pub(super) fn batch(
    stream: &mut impl Read,
    input: &mut Vec<u8>,
    stats: &crate::metrics::Counters,
) -> Result<Option<String>, String> {
    let mut bytes = [0u8; 16384];
    for _ in 0..4 {
        match stream.read(&mut bytes) {
            Ok(0) => return Ok(Some("Conexión LAN cerrada".into())),
            Ok(n) => {
                stats.rx.fetch_add(n as u64, Ordering::Relaxed);
                if input.len() + n > MAX_FRAME * 2 + 8 {
                    return Err("Buffer LAN excedido".into());
                }
                input.extend_from_slice(&bytes[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            // Caller drains complete frames before propagating terminal status.
            Err(e) => return Ok(Some(e.to_string())),
        }
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    struct FrameThenAbort {
        bytes: std::io::Cursor<Vec<u8>>,
    }
    impl Read for FrameThenAbort {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.bytes.position() == self.bytes.get_ref().len() as u64 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionAborted,
                    "injected abort",
                ));
            }
            self.bytes.read(out)
        }
    }
    #[test]
    fn frame_before_abort_remains_available_for_decode() {
        let expected = Packet::Error("Fábrica supera el máximo".into());
        let body = protocol::encode(&expected).unwrap();
        let mut wire = (body.len() as u32).to_le_bytes().to_vec();
        wire.extend(body);
        let mut reader = FrameThenAbort {
            bytes: std::io::Cursor::new(wire.clone()),
        };
        let mut input = Vec::new();
        let stats = crate::metrics::Counters::default();
        assert_eq!(
            batch(&mut reader, &mut input, &stats).unwrap(),
            Some("injected abort".into())
        );
        assert_eq!(input, wire);
        assert_eq!(protocol::decode(&input[4..]).unwrap(), expected);
    }
}
