//! Delta selected only when measured encoding saves >=20%; periodic/full recovery stays canonical.
use super::*;
pub(super) struct Replication {
    pub base: Option<(u64, String)>,
    full_at: Instant,
    waiting: bool,
}
impl Default for Replication {
    fn default() -> Self {
        Self {
            base: None,
            full_at: Instant::now(),
            waiting: false,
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
        let full = Packet::Snapshot {
            tick,
            host,
            guest,
            paused,
            costs,
            world: world.clone(),
        };
        let full_size = autofact_net::protocol::encode(&full)?.len();
        let mut packet = full;
        let mut bytes = full_size;
        let mut delta = false;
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
                            packet = p;
                            delta = true;
                        }
                    }
                }
            }
        }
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
        s: &mut Session,
        tick: u64,
        host: Pose,
        guest: Pose,
        paused: bool,
        costs: bool,
        world: String,
    ) -> Result<(), String> {
        let started = Instant::now();
        s.world.load_from_str(&world)?;
        self.metrics.world_bytes = world.len();
        self.metrics.apply_us = started.elapsed().as_micros();
        self.replication.base = Some((tick, world));
        self.replication.waiting = false;
        self.tick = tick;
        s.bg_cache_key = None;
        s.paused = paused;
        s.build_mode = if costs {
            crate::BuildMode::Cost
        } else {
            crate::BuildMode::Sandbox
        };
        if s.remote_engineer.is_none() {
            s.cam
                .center_on(guest.x, guest.y, s.cam.view_w, s.cam.view_h);
            s.cam_follow = true;
        }
        install(s, guest);
        self.motion.push(host);
        s.remote_engineer = self.motion.advance(0.).map(remote);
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
