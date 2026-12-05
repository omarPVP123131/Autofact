//! Engineering overlays, in the original draw/telemetry order.
use super::*;
mod build_ghost;
mod construction;
mod flow;
mod ports;
mod power;
mod selection;
use ports::{emit_ports, emit_tunnel_span};

impl Session {
    pub(super) fn pack_scene_overlays(&mut self, out: &mut Vec<f32>) {
        let chev_slide = ((self.sim_time * 2.2).fract() - 0.5) * 0.12;
        self.pack_power_zones();
        self.pack_flow_diagnostics(chev_slide);
        self.pack_construction_overlay(chev_slide);
        self.pack_selection_overlay(chev_slide, out);
    }
}
