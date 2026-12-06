//! Delta selected only when measured encoding saves >=20%; periodic/full recovery stays canonical.
use super::*;
pub(super) struct Replication {
    pub base: Option<(u64, std::sync::Arc<str>)>,
    full_at: Instant,
    pub(super) waiting: bool,
    decoder: Option<crate::native_replica::Decoder>,
    waiting_since: Option<Instant>,
    waiting_tick: u64,
    encoder: autofact_core::world::ReplicaEncoder,
}
impl Default for Replication {
    fn default() -> Self {
        Self {
            base: None,
            full_at: Instant::now(),
            waiting: false,
            decoder: None,
            waiting_since: None,
            waiting_tick: u64::MAX,
            encoder: Default::default(),
        }
    }
}
impl Replication {
    pub(super) fn begin_recovery(&mut self) {
        self.waiting = true;
        self.waiting_since = Some(Instant::now());
        self.waiting_tick = u64::MAX;
    }
    pub(super) fn expired(&self) -> bool {
        self.waiting_since
            .is_some_and(|t| t.elapsed() > Duration::from_secs(10))
    }
    pub(super) fn recovery_full(&mut self, tick: u64) {
        if self.waiting && self.waiting_tick == u64::MAX {
            self.waiting_tick = tick;
        }
    }
}
impl NativeLan {
    pub(super) fn reset_replication(&mut self) {
        self.replication = Default::default();
        self.live = Default::default();
        self.motion = Default::default();
        self.metrics = Default::default();
    }
    pub(super) fn send_snapshot(&mut self, s: &mut Session) -> Result<(), String> {
        // Keep at most two outstanding publications/control frames before doing
        // any O(world) work. Never drop an enqueued delta or advance its baseline.
        if self.peer.as_ref().is_some_and(|p| p.traffic().pending >= 2) {
            self.last_send = Instant::now();
            self.metrics.send_deferred += 1;
            return Ok(());
        }
        let started = Instant::now();
        let world = self.replication.encoder.encode(&s.world);
        self.metrics.formatted_entities = self.replication.encoder.formatted;
        self.metrics.reused_entities = self.replication.encoder.reused;
        let tick = self.tick.wrapping_add(1);
        let topology = s.world.topology_revision();
        let host = pose(s);
        let guest = pose(self.guest.as_ref().ok_or("Falta ingeniero LAN")?);
        let paused = s.paused;
        let costs = s.build_mode == crate::BuildMode::Cost;
        let full_size = autofact_net::protocol::snapshot_size(world.len()).map_err(|_|format!("LAN no disponible: fábrica de {} B supera el máximo de {} B de texto; reduce el mapa antes de reintentar. La fábrica local sigue intacta",world.len(),autofact_net::MAX_FRAME-autofact_net::protocol::SNAPSHOT_HEADER))?;
        let mut chosen = None;
        let mut bytes = full_size;
        if self.replication.full_at.elapsed() < Duration::from_secs(2) {
            if let Some((base_tick, old)) = &self.replication.base {
                if let Some(patch) = autofact_net::delta::Patch::between(old, &world) {
                    let p = Packet::Delta {
                        topology,
                        base_tick: *base_tick,
                        tick,
                        host,
                        guest,
                        paused,
                        costs,
                        patch,
                    };
                    if let Ok(v) = autofact_net::protocol::encode(&p) {
                        if v.len() * 5 < full_size * 4 {
                            bytes = v.len();
                            chosen = Some(p);
                        }
                    }
                }
            }
        }
        let delta = chosen.is_some();
        let world: std::sync::Arc<str> = world.into();
        let packet = chosen.unwrap_or_else(|| Packet::Snapshot {
            tick,
            topology,
            host,
            guest,
            paused,
            costs,
            world: world.to_string(),
        });
        self.metrics.serialize_us = started.elapsed().as_micros();
        self.metrics.world_bytes = world.len();
        self.metrics.full_bytes = full_size;
        if self.peer.as_ref().is_some_and(|p| p.send(packet)) {
            self.tick = tick;
            self.last_send = Instant::now();
            self.replication.base = Some((tick, world));
            self.metrics.sent_bytes = bytes;
            if delta {
                self.metrics.delta += 1;
            } else {
                self.metrics.full += 1;
                self.replication.full_at = Instant::now();
            }
        }
        Ok(())
    }
    pub(super) fn install_world(
        &mut self,
        _s: &mut Session,
        tick: u64,
        topology: u64,
        host: Pose,
        guest: Pose,
        paused: bool,
        costs: bool,
        world: String,
    ) -> Result<(), String> {
        let world: std::sync::Arc<str> = world.into();
        self.metrics.world_bytes = world.len();
        self.replication.base = Some((tick, world.clone()));
        let decoder = self
            .replication
            .decoder
            .get_or_insert_with(crate::native_replica::Decoder::new);
        if !decoder.submit(crate::native_replica::Frame {
            tick,
            topology,
            host,
            guest,
            paused,
            costs,
            text: world,
        }) {
            self.metrics.decode_queue_full += 1;
        }
        Ok(())
    }
    pub(super) fn poll_replica(&mut self, s: &mut Session) -> Result<(), String> {
        let Some(result) = self.replication.decoder.as_ref().and_then(|d| d.poll()) else {
            return Ok(());
        };
        let prepared = result?;
        let started = Instant::now();
        let f = prepared.frame;
        if f.tick <= self.tick {
            return Ok(());
        }
        self.metrics.apply_us = prepared.parse_us;
        if let Some(w) = prepared.world {
            s.world = w;
            s.bg_cache_key = None;
        } else if let Some(edits) = prepared.edits {
            self.metrics.edited_entities = edits.apply(&mut s.world)?;
            self.metrics.incremental += 1;
        } else {
            self.metrics.parse_skipped += 1;
        }
        self.tick = f.tick;
        if self.replication.waiting && f.tick >= self.replication.waiting_tick {
            self.replication.waiting = false;
            self.replication.waiting_since = None;
        }
        s.lan_topology = f.topology;
        if !self.live.initialized {
            s.paused = f.paused;
        }
        s.build_mode = if f.costs {
            crate::BuildMode::Cost
        } else {
            crate::BuildMode::Sandbox
        };
        if s.remote_engineer.is_none() {
            s.cam
                .center_on(f.guest.x, f.guest.y, s.cam.view_w, s.cam.view_h);
            s.cam_follow = true;
        }
        if self.live.latest.is_none() {
            install(s, f.guest);
            self.motion.push(f.host);
        }
        s.remote_engineer = if self.replication.waiting {
            None
        } else {
            self.motion.advance(0.).map(remote)
        };
        if !self.replication.waiting {
            self.status = "LAN · Listo · invitado 2/2".into();
        }
        self.metrics.handoff_us = started.elapsed().as_micros();
        Ok(())
    }
    pub(super) fn receive_delta(
        &mut self,
        s: &mut Session,
        base_tick: u64,
        tick: u64,
        topology: u64,
        host: Pose,
        guest: Pose,
        paused: bool,
        costs: bool,
        patch: autofact_net::delta::Patch,
    ) -> Result<(), String> {
        if tick <= self.tick
            || self
                .replication
                .base
                .as_ref()
                .is_some_and(|(t, _)| tick <= *t)
        {
            return Ok(());
        }
        let world = self
            .replication
            .base
            .as_ref()
            .filter(|(t, _)| *t == base_tick)
            .and_then(|(_, old)| patch.apply(old).ok());
        if let Some(world) = world {
            self.install_world(s, tick, topology, host, guest, paused, costs, world)?;
            self.metrics.delta += 1;
        } else if !self.replication.waiting
            && self.peer.as_ref().is_some_and(|p| p.send(Packet::Resync))
        {
            self.replication.base = None;
            self.replication.begin_recovery();
            s.remote_engineer = None;
            s.lan_commands.clear();
            self.status = "LAN · Recuperando mundo · acciones suspendidas".into();
            self.metrics.resync += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod recovery_state_tests {
    use super::*;
    #[test]
    fn old_decode_does_not_clear_recovery_and_deadline_is_bounded() {
        let mut r = Replication::default();
        r.begin_recovery();
        assert!(r.waiting);
        assert!(!r.expired());
        r.recovery_full(10);
        assert_eq!(r.waiting_tick, 10);
        r.recovery_full(11);
        assert_eq!(r.waiting_tick, 10);
        r.waiting_since = Some(Instant::now() - Duration::from_secs(11));
        assert!(r.expired());
    }
}
