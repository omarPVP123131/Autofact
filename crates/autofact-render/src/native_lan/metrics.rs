//! Session-local observability. Timing is diagnostic, not deterministic simulation state.
use super::*;
pub(super) struct Metrics {
    pub traffic: autofact_net::Traffic,
    previous: autofact_net::Traffic,
    sampled: Instant,
    pub tx_bps: u64,
    pub rx_bps: u64,
    pub world_bytes: usize,
    pub full_bytes: usize,
    pub sent_bytes: usize,
    pub full: u64,
    pub delta: u64,
    pub resync: u64,
    pub serialize_us: u128,
    pub apply_us: u128,
    pub handoff_us: u128,
    pub parse_skipped: u64,
    pub decode_queue_full: u64,
    pub incremental: u64,
    pub send_deferred: u64,
    pub edited_entities: usize,
    pub formatted_entities: usize,
    pub reused_entities: usize,
}
impl Default for Metrics {
    fn default() -> Self {
        Self {
            traffic: Default::default(),
            previous: Default::default(),
            sampled: Instant::now(),
            tx_bps: 0,
            rx_bps: 0,
            world_bytes: 0,
            full_bytes: 0,
            sent_bytes: 0,
            full: 0,
            delta: 0,
            resync: 0,
            serialize_us: 0,
            apply_us: 0,
            handoff_us: 0,
            parse_skipped: 0,
            decode_queue_full: 0,
            incremental: 0,
            send_deferred: 0,
            edited_entities: 0,
            formatted_entities: 0,
            reused_entities: 0,
        }
    }
}
impl Metrics {
    pub fn sample(&mut self, p: &Peer) {
        self.traffic = p.traffic();
        let dt = self.sampled.elapsed().as_secs_f64();
        if dt >= 1. {
            self.tx_bps = ((self.traffic.tx.saturating_sub(self.previous.tx)) as f64 / dt) as u64;
            self.rx_bps = ((self.traffic.rx.saturating_sub(self.previous.rx)) as f64 / dt) as u64;
            self.previous = self.traffic;
            self.sampled = Instant::now();
        }
    }
}
impl NativeLan {
    pub fn metrics_lines(&self) -> [String; 2] {
        let m = &self.metrics;
        [
            format!(
                "TCP ↑ {} B/s ↓ {} B/s · cola llena {}",
                m.tx_bps, m.rx_bps, m.traffic.full
            ),
            format!(
                "Mundo {} B · full/delta {}/{} · serial/aplicar {} / {} µs",
                m.world_bytes, m.full, m.delta, m.serialize_us, m.apply_us
            ),
        ]
    }
    pub fn metrics_json(&self) -> String {
        let m = &self.metrics;
        format!("{{\"tx_bytes\":{},\"rx_bytes\":{},\"tx_bps\":{},\"rx_bps\":{},\"queue_full\":{},\"world_bytes\":{},\"full_bytes\":{},\"packet_bytes\":{},\"full\":{},\"delta\":{},\"resync\":{},\"serialize_us\":{},\"apply_us\":{},\"handoff_us\":{},\"parse_skipped\":{},\"decode_queue_full\":{},\"incremental\":{},\"edited_entities\":{},\"formatted_entities\":{},\"reused_entities\":{},\"send_deferred\":{},\"pending_frames\":{},\"live_frame\":{},\"move_ack\":{},\"predicted_pending\":{}}}",m.traffic.tx,m.traffic.rx,m.tx_bps,m.rx_bps,m.traffic.full,m.world_bytes,m.full_bytes,m.sent_bytes,m.full,m.delta,m.resync,m.serialize_us,m.apply_us,m.handoff_us,m.parse_skipped,m.decode_queue_full,m.incremental,m.edited_entities,m.formatted_entities,m.reused_entities,m.send_deferred,m.traffic.pending,self.live.latest.map_or(0,|v|v.frame),self.live.latest.map_or(0,|v|v.move_ack),self.live.pending_len())
    }
}
