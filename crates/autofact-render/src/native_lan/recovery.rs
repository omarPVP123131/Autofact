//! Explicit retry, endpoint and latency. No automatic reconnect or action replay.
use super::*;
impl NativeLan {
    pub fn can_retry(&self) -> bool {
        !self.active() && self.endpoint.is_some()
    }
    pub fn retry(&mut self, s: &mut Session) -> Result<(), String> {
        let addr = self
            .endpoint
            .ok_or("No hay conexión LAN anterior que reintentar")?;
        self.join(s, addr)
    }
    pub fn connection_detail(&self) -> String {
        if self.hosting() {
            format!(
                "Puerto {GAME_PORT} · {}/2 ingenieros · red de confianza",
                if self.ready { 2 } else { 1 }
            )
        } else if let Some(addr) = self.endpoint {
            let state = self.sync_state();
            match self.latency_ms {
                Some(ms) if self.active() => format!("{addr} · {state} · RTT {ms} ms"),
                _ => format!("{addr} · {state}"),
            }
        } else {
            "LAN · 2 ingenieros · solo red de confianza".into()
        }
    }
    pub fn sync_state(&self) -> &'static str {
        if !self.active() {
            "Desconectado"
        } else if !self.ready {
            "Conectando"
        } else if !self.hosting() && (self.replication.waiting || self.tick == 0) {
            "Recuperando mundo"
        } else {
            "Listo"
        }
    }
    pub(super) fn reset_probe(&mut self) {
        self.ping_wait = None;
        self.latency_ms = None;
        self.last_ping = Instant::now() - Duration::from_secs(1);
    }
    pub(super) fn send_probe(&mut self) {
        if self
            .ping_wait
            .is_some_and(|(_, t)| t.elapsed() >= Duration::from_secs(3))
        {
            self.ping_wait = None;
            self.latency_ms = None;
        }
        if self.ping_wait.is_none() && self.last_ping.elapsed() >= Duration::from_secs(1) {
            self.ping_id = self.ping_id.wrapping_add(1);
            if self
                .peer
                .as_ref()
                .is_some_and(|p| p.send(Packet::Ping(self.ping_id)))
            {
                let now = Instant::now();
                self.ping_wait = Some((self.ping_id, now));
                self.last_ping = now;
            }
        }
    }
    pub(super) fn receive_probe(&mut self, n: u64) {
        if let Some((id, t)) = self.ping_wait {
            if id == n {
                self.latency_ms = Some(t.elapsed().as_millis());
                self.ping_wait = None;
            }
        }
    }
}
