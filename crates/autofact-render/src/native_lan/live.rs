//! Bounded 50 Hz input prediction/replay and 25 Hz authoritative presentation.
//! Factory decoding never gates an already-ready actor or the host solar clock.
use super::*;
use autofact_net::LiveState;
use std::collections::VecDeque;
pub(super) const STEP: f32 = 0.02;
const HISTORY: usize = 64;
#[derive(Clone, Copy)]
struct Move {
    seq: u64,
    x: f32,
    y: f32,
}
pub(super) struct Live {
    pub latest: Option<LiveState>,
    pub initialized: bool,
    applied_frame: u64,
    frame: u64,
    last_sent: Instant,
    host_budget: f32,
    host_queue: VecDeque<Move>,
    move_ack: u64,
    client_acc: f32,
    pending: VecDeque<Move>,
}
impl Default for Live {
    fn default() -> Self {
        Self {
            latest: None,
            initialized: false,
            applied_frame: 0,
            frame: 0,
            last_sent: Instant::now() - Duration::from_secs(1),
            host_budget: 0.0,
            host_queue: VecDeque::new(),
            move_ack: 0,
            client_acc: 0.0,
            pending: VecDeque::new(),
        }
    }
}
impl Live {
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
}
fn input(m: Move) -> FrameInput {
    FrameInput {
        move_x: m.x,
        move_y: m.y,
        ..Default::default()
    }
}
impl NativeLan {
    pub(super) fn receive_live(&mut self, s: &mut Session, state: LiveState) -> Result<(), String> {
        if state.move_ack > self.seq {
            return Err("ACK de movimiento futuro".into());
        }
        if self.live.latest.is_none_or(|old| state.frame > old.frame) {
            if self
                .live
                .latest
                .is_some_and(|old| state.move_ack < old.move_ack)
            {
                return Err("ACK de movimiento retrocedió".into());
            }
            self.live.latest = Some(state);
            self.apply_live(s);
        }
        Ok(())
    }
    pub(super) fn apply_live(&mut self, s: &mut Session) {
        if self.replication.waiting {
            return;
        }
        let Some(state) = self.live.latest else {
            return;
        };
        if state.frame <= self.live.applied_frame {
            return;
        }
        self.live.applied_frame = state.frame;
        self.live.initialized = true;
        s.paused = state.paused;
        s.solar_mode = match state.solar_mode {
            1 => crate::SolarMode::FixedDay,
            2 => crate::SolarMode::FixedNight,
            _ => crate::SolarMode::AutoCycle,
        };
        s.solar_phase = state.solar_phase;
        s.sim_time = state.sim_time;
        s.night_mode = s.solar_state().0 > 0.45;
        // Reconcile from the host, then replay only inputs it has not simulated.
        install(s, state.guest);
        s.player_vx = state.velocity[0];
        s.player_vy = state.velocity[1];
        self.live.pending.retain(|m| m.seq > state.move_ack);
        for &m in &self.live.pending {
            s.integrate_engineer(STEP, &input(m), true);
            s.animate_engineer(STEP, false);
        }
        self.motion.push(state.host);
        s.remote_engineer = self.motion.advance(0.0).map(remote);
    }
    pub(super) fn queue_move(&mut self, seq: u64, x: f32, y: f32) -> Result<(), String> {
        if seq <= self.last_seq {
            return Ok(());
        }
        if self.live.host_queue.len() >= HISTORY {
            return Err("Cola de movimiento LAN excedida".into());
        }
        self.last_seq = seq;
        self.last_move = Instant::now();
        self.live.host_queue.push_back(Move { seq, x, y });
        Ok(())
    }
    pub(super) fn simulate_guest(&mut self, s: &mut Session, dt: f32) {
        let Some(g) = &mut self.guest else {
            return;
        };
        // Credit is host-owned: queued or forged commands cannot accelerate time.
        let elapsed = if dt.is_finite() {
            dt.clamp(0.0, 0.5)
        } else {
            0.0
        };
        self.live.host_budget = (self.live.host_budget + elapsed).min(0.5);
        g.paused = s.paused;
        std::mem::swap(&mut g.world, &mut s.world);
        while self.live.host_budget + 0.000001 >= STEP {
            let Some(m) = self.live.host_queue.pop_front() else {
                break;
            };
            g.advance_remote_engineer(STEP, &input(m));
            self.live.move_ack = m.seq;
            self.live.host_budget = (self.live.host_budget - STEP).max(0.0);
        }
        // Never bank idle seconds for a future burst, but do not discard elapsed
        // command time merely because this renderer missed its 100 ms deadline.
        if self.live.host_queue.is_empty() {
            self.live.host_budget = self.live.host_budget.min(STEP);
        }
        if self.last_move.elapsed() > Duration::from_millis(350) {
            g.player_vx = 0.0;
            g.player_vy = 0.0;
        }
        std::mem::swap(&mut g.world, &mut s.world);
        s.remote_engineer = Some(remote(pose(g)));
    }
    pub(super) fn predict_and_send(&mut self, s: &mut Session, controls: &FrameInput) {
        if !self.live.initialized || self.replication.waiting || s.remote_engineer.is_none() {
            self.live.pending.clear();
            self.live.client_acc = 0.0;
            return;
        }
        self.live.client_acc = (self.live.client_acc + self.frame_dt).min(0.1);
        let (mut x, mut y) = (controls.move_x, controls.move_y);
        if s.cam.projection == crate::Projection::Orbit3D {
            let (sin, cos) = s.cam.yaw.sin_cos();
            (x, y) = (x * cos - y * sin, x * sin + y * cos);
        }
        let len = x.hypot(y).max(1.0);
        x /= len;
        y /= len;
        while self.live.client_acc + 0.000001 >= STEP && self.live.pending.len() < HISTORY {
            let m = Move {
                seq: self.seq.wrapping_add(1),
                x,
                y,
            };
            if !self
                .peer
                .as_ref()
                .is_some_and(|p| p.send(Packet::Move { seq: m.seq, x, y }))
            {
                break;
            }
            self.seq = m.seq;
            self.live.pending.push_back(m);
            s.integrate_engineer(STEP, &input(m), true);
            s.animate_engineer(STEP, true);
            self.live.client_acc = (self.live.client_acc - STEP).max(0.0);
        }
        if s.cam.first_person {
            s.attach_first_person(s.cam.view_w as usize, s.cam.view_h as usize);
        }
    }
    pub(super) fn send_live(&mut self, s: &Session) {
        if self.live.last_sent.elapsed() < Duration::from_millis(40) {
            return;
        }
        // Never grow a control queue behind a congested factory stream.
        if self.peer.as_ref().is_none_or(|p| p.traffic().pending >= 2) {
            return;
        }
        let Some(g) = &self.guest else {
            return;
        };
        let state = LiveState {
            frame: self.live.frame.wrapping_add(1),
            move_ack: self.live.move_ack,
            host: pose(s),
            guest: pose(g),
            velocity: [g.player_vx, g.player_vy],
            solar_mode: s.solar_mode.code(),
            solar_phase: s.solar_phase,
            sim_time: s.sim_time,
            paused: s.paused,
        };
        if self
            .peer
            .as_ref()
            .is_some_and(|p| p.send(Packet::Live(state)))
        {
            self.live.frame = state.frame;
            self.live.last_sent = Instant::now();
        }
    }
}
#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
