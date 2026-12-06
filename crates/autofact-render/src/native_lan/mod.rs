//! Two engineers, one authoritative factory; measured deltas with full recovery.
mod authority;
pub(crate) mod belt_removal;
pub(crate) mod belt_results;
pub(crate) mod belt_routes;
mod client;
pub(crate) mod configuration;
pub(crate) mod cooperation;
mod interpolation;
pub(crate) mod inventory;
mod live;
mod metrics;
pub(crate) mod paste;
mod recovery;
mod replication;
mod safety;
use crate::{FrameInput, HudConfig, Session};
use autofact_net::{
    discovery::{Advertiser, Scanner},
    Packet, Peer, Pose, GAME_PORT, VERSION,
};
use std::{
    net::{Ipv4Addr, SocketAddr, TcpListener},
    time::{Duration, Instant},
};
pub(crate) struct NativeLan {
    listener: Option<TcpListener>,
    advertiser: Option<Advertiser>,
    pub scanner: Option<Scanner>,
    peer: Option<Peer>,
    guest: Option<Box<Session>>,
    backup: Option<Box<Session>>,
    ready: bool,
    closing: Option<safety::Closing>,
    pending: std::collections::BTreeSet<u64>,
    belt_pending: std::collections::BTreeMap<u64, belt_results::Pending>,
    unconfirmed: usize,
    motion: interpolation::RemoteMotion,
    metrics: metrics::Metrics,
    replication: replication::Replication,
    endpoint: Option<SocketAddr>,
    ping_id: u64,
    ping_wait: Option<(u64, Instant)>,
    last_ping: Instant,
    pub latency_ms: Option<u128>,
    last_seq: u64,
    seq: u64,
    live: live::Live,
    frame_dt: f32,
    last_move: Instant,
    last_send: Instant,
    connected: Instant,
    tick: u64,
    pub status: String,
    pub manual: String,
    pub manual_open: bool,
}
impl Default for NativeLan {
    fn default() -> Self {
        Self {
            listener: None,
            advertiser: None,
            scanner: None,
            peer: None,
            guest: None,
            backup: None,
            ready: false,
            closing: None,
            pending: Default::default(),
            belt_pending: Default::default(),
            unconfirmed: 0,
            motion: Default::default(),
            metrics: Default::default(),
            replication: Default::default(),
            endpoint: None,
            ping_id: 0,
            ping_wait: None,
            last_ping: Instant::now(),
            latency_ms: None,
            last_seq: 0,
            seq: 0,
            live: Default::default(),
            frame_dt: 0.0,
            last_move: Instant::now(),
            last_send: Instant::now(),
            connected: Instant::now(),
            tick: 0,
            status: "LAN inactiva".into(),
            manual: String::new(),
            manual_open: false,
        }
    }
}
impl NativeLan {
    pub fn active(&self) -> bool {
        self.listener.is_some() || self.backup.is_some()
    }
    pub fn hosting(&self) -> bool {
        self.listener.is_some()
    }
    pub fn host(&mut self, s: &mut Session) -> Result<(), String> {
        if self.active() {
            return Err("Desconecta la sesión LAN actual primero".into());
        }
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, GAME_PORT))
            .map_err(|e| format!("No se pudo alojar: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        self.advertiser = Advertiser::bind(GAME_PORT).ok();
        self.status = if self.advertiser.is_some() {
            format!("Anfitrión :{GAME_PORT} · esperando ingeniero")
        } else {
            format!("Anfitrión :{GAME_PORT} · descubrimiento no disponible; usa IP")
        };
        self.listener = Some(listener);
        self.endpoint = None;
        self.reset_probe();
        self.reset_replication();
        s.set_status(self.status.clone());
        Ok(())
    }
    pub fn scan(&mut self) -> Result<(), String> {
        self.scanner = Some(Scanner::start().map_err(|e| e.to_string())?);
        self.status = "Buscando partidas LAN (5 s)…".into();
        Ok(())
    }
    pub fn join(&mut self, s: &mut Session, addr: SocketAddr) -> Result<(), String> {
        if self.active() {
            return Err("Desconecta la sesión LAN actual primero".into());
        }
        if !autofact_net::local_address(addr.ip()) || addr.port() == 0 {
            return Err("Solo IPv4 privada LAN, local o loopback; puerto no nulo".into());
        }
        let mut next = Session::new(crate::World::new(), s.hud, 1100, 820);
        next.cam = s.cam;
        next.canvas_hotbar_enabled = false;
        next.lan_client = true;
        next.belt_feedback = s.belt_feedback.clone();
        next.belt_feedback.disconnect();
        s.lan_commands.clear();
        self.pending.clear();
        self.belt_pending.clear();
        self.unconfirmed = 0;
        self.backup = Some(Box::new(std::mem::replace(s, next)));
        self.peer = Some(Peer::connect(addr));
        self.endpoint = Some(addr);
        self.reset_probe();
        self.reset_replication();
        self.connected = Instant::now();
        self.replication.begin_recovery();
        self.ready = false;
        self.seq = 0;
        self.last_seq = 0;
        self.tick = 0;
        self.status = format!("Conectando a {addr}…");
        self.peer.as_ref().unwrap().send(Packet::Hello(VERSION));
        Ok(())
    }
    pub fn leave(&mut self, s: &mut Session) {
        for c in std::mem::take(&mut s.lan_commands) {
            belt_results::not_sent(s, c);
        }
        s.belt_feedback.disconnect();
        let feedback = s.belt_feedback.clone();
        self.belt_pending.clear();
        self.unconfirmed = self.pending.len();
        self.pending.clear();
        self.closing = None;
        s.lan_commands.clear();
        self.peer = None;
        self.listener = None;
        self.advertiser = None;
        self.guest = None;
        self.ready = false;
        self.reset_probe();
        self.reset_replication();
        s.remote_engineer = None;
        if let Some(old) = self.backup.take() {
            *s = *old;
            s.lan_commands.clear();
        }
        s.belt_feedback = feedback;
        self.status = if self.unconfirmed > 0 {
            format!("LAN desconectada · {} acción(es) sin confirmar; revisa al anfitrión antes de repetir",self.unconfirmed)
        } else {
            "LAN desconectada · partida local restaurada".into()
        };
    }
    pub fn before_frame(&mut self, s: &mut Session, dt: f32) {
        self.frame_dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        if let Some(a) = &self.advertiser {
            a.poll()
        }
        if let Some(scan) = &mut self.scanner {
            scan.poll()
        }
        if self.closing.is_some() {
            self.poll_closing(s);
            return;
        }
        if self.listener.is_some() && self.peer.is_none() {
            if let Ok((stream, addr)) = self.listener.as_ref().unwrap().accept() {
                if !autofact_net::local_address(addr.ip()) {
                    return;
                }
                self.reset_replication();
                self.peer = Some(Peer::accepted(stream));
                self.connected = Instant::now();
                self.last_seq = 0;
                self.ready = false;
            }
        }
        if self.peer.is_none() {
            return;
        }
        let mut failure = None;
        for _ in 0..16 {
            let Some(packet) = self.peer.as_ref().and_then(Peer::poll) else {
                break;
            };
            match packet {
                Ok(p) => {
                    let r = if self.hosting() {
                        self.host_packet(s, p)
                    } else {
                        self.client_packet(s, p)
                    };
                    if let Err(e) = r {
                        failure = Some(e);
                        break;
                    }
                }
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        if !self.hosting() && failure.is_none() {
            if let Err(e) = self.poll_replica(s) {
                failure = Some(e);
            }
        }
        if !self.ready && self.connected.elapsed() > Duration::from_secs(4) {
            failure = Some("Tiempo de conexión LAN agotado".into())
        }
        if self.peer.as_ref().is_some_and(|p| !p.alive()) {
            failure.get_or_insert("Conexión LAN cerrada".into());
        }
        if !self.hosting() && self.replication.expired() {
            failure = Some(
                "Recuperación LAN agotada: no llegó un mundo válido; reintenta la conexión".into(),
            );
        }
        if let Some(e) = failure {
            if self.hosting() {
                self.reject_peer(s, e);
            } else {
                self.leave(s);
                self.status = if self.unconfirmed > 0 {
                    format!(
                        "{e} · {} acción(es) sin confirmar; revisa al anfitrión antes de repetir",
                        self.unconfirmed
                    )
                } else {
                    e
                };
                s.set_status(self.status.clone());
            }
            return;
        }
        if let Some(p) = &self.peer {
            self.metrics.sample(p);
        }
        if !self.hosting() && self.ready && !self.replication.waiting {
            self.apply_live(s);
            s.remote_engineer = self.motion.advance(dt).map(remote);
        }
        if self.hosting() && self.ready {
            self.move_guest(s, dt);
        }
    }
    pub fn after_frame(&mut self, s: &mut Session, input: &FrameInput) {
        if !self.ready {
            return;
        }
        if self.hosting() {
            self.send_live(s);
            if self.last_send.elapsed() >= Duration::from_millis(100) {
                if let Err(e) = self.send_snapshot(s) {
                    self.reject_peer(s, e);
                }
            }
        } else {
            self.send_probe();
            self.send_client(s, input)
        }
    }
}
fn pose(s: &Session) -> Pose {
    Pose {
        x: s.player_x,
        y: s.player_y,
        angle: s.player_angle,
        phase: s.walk_phase,
    }
}
fn install(s: &mut Session, p: Pose) {
    s.player_x = p.x;
    s.player_y = p.y;
    s.player_angle = p.angle;
    s.walk_phase = p.phase;
}
fn remote(p: Pose) -> [f32; 4] {
    [p.x, p.y, p.angle, p.phase]
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod configuration_tests;
#[cfg(test)]
mod cooperation_tests;
#[cfg(test)]
mod disruption_tests;
#[cfg(test)]
mod recovery_tests;

#[cfg(test)]
mod scaling_tests;
