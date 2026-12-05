//! Delta selected only when measured encoding saves >=20%; periodic/full recovery stays canonical.
use super::*;
pub(super) struct Replication {
    pub base: Option<(u64, std::sync::Arc<str>)>,
    full_at: Instant,
    pub(super) waiting: bool,
    decoder: Option<crate::native_replica::Decoder>,
}
impl Default for Replication {
    fn default() -> Self {
        Self {
            base: None,
            full_at: Instant::now(),
            waiting: false,
            decoder: None,
        }
    }
}
impl NativeLan {
    pub(super) fn reset_replication(&mut self) {
        self.replication = Default::default();
        self.motion = Default::default();
        self.metrics = Default::default();
    }
    pub(super) fn send_snapshot(&mut self, s: &mut Session) -> Result<(), String> {
        let started = Instant::now();
        let world = s.world.save_to_string();
        let tick = self.tick.wrapping_add(1);
        let host = pose(s);
        let guest = pose(self.guest.as_ref().ok_or("Falta ingeniero LAN")?);
        let paused = s.paused;
        let costs = s.build_mode == crate::BuildMode::Cost;
        let full_size = autofact_net::protocol::snapshot_size(world.len())?;
        let mut chosen = None;
        let mut bytes = full_size;
        if self.replication.full_at.elapsed() < Duration::from_secs(2) {
            if let Some((base_tick, old)) = &self.replication.base {
                if let Some(patch) = autofact_net::delta::Patch::between(old, &world) {
                    let p = Packet::Delta {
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
        } else {
            self.metrics.parse_skipped += 1;
        }
        self.tick = f.tick;
        self.replication.waiting = false;
        s.paused = f.paused;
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
        install(s, f.guest);
        self.motion.push(f.host);
        s.remote_engineer = self.motion.advance(0.).map(remote);
        self.metrics.handoff_us = started.elapsed().as_micros();
        Ok(())
    }
    pub(super) fn receive_delta(
        &mut self,
        s: &mut Session,
        base_tick: u64,
        tick: u64,
        host: Pose,
        guest: Pose,
        paused: bool,
        costs: bool,
        patch: autofact_net::delta::Patch,
    ) -> Result<(), String> {
        if tick <= self.tick {
            return Ok(());
        }
        let world = self
            .replication
            .base
            .as_ref()
            .filter(|(t, _)| *t == base_tick)
            .and_then(|(_, old)| patch.apply(old).ok());
        if let Some(world) = world {
            self.install_world(s, tick, host, guest, paused, costs, world)?;
            self.metrics.delta += 1;
        } else if !self.replication.waiting
            && self.peer.as_ref().is_some_and(|p| p.send(Packet::Resync))
        {
            self.replication.waiting = true;
            self.metrics.resync += 1;
        }
        Ok(())
    }
}
