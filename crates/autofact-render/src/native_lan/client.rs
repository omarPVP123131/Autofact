//! Client replicas never tick the factory or write the local save slot.
use super::*;
impl NativeLan {
    pub(super) fn client_packet(&mut self, s: &mut Session, p: Packet) -> Result<(), String> {
        match p {
            Packet::Hello(v) if v == VERSION && !self.ready => {
                self.ready = true;
                self.status = "LAN · Recuperando mundo · esperando réplica válida".into();
                Ok(())
            }
            Packet::Snapshot {
                topology,
                tick,
                host,
                guest,
                paused,
                costs,
                world,
            } if self.ready => {
                if tick > self.tick
                    && self
                        .replication
                        .base
                        .as_ref()
                        .is_none_or(|(base, _)| tick > *base)
                {
                    self.replication.recovery_full(tick);
                    self.install_world(s, tick, topology, host, guest, paused, costs, world)?;
                    self.metrics.full += 1;
                }
                Ok(())
            }
            Packet::Delta {
                topology,
                base_tick,
                tick,
                host,
                guest,
                paused,
                costs,
                patch,
            } if self.ready => self.receive_delta(
                s, base_tick, tick, topology, host, guest, paused, costs, patch,
            ),
            Packet::Pong(n) if self.ready => {
                self.receive_probe(n);
                Ok(())
            }
            Packet::Hello(_) => Err(format!(
                "Protocolo LAN incompatible; ambos deben usar versión {VERSION}"
            )),
            Packet::BeltResult { seq, result } if self.ready => {
                let Some(pending) = self.belt_pending.get(&seq).copied() else {
                    return Ok(());
                };
                let (kind, result) = super::belt_results::from_wire(result);
                if kind != pending.action.kind()
                    || result.as_ref().is_ok_and(|r| {
                        Some(r.count as usize)
                            != pending.action.route().cells().ok().map(|v| v.len())
                    })
                {
                    return Err("Resultado de tramo no corresponde a su solicitud".into());
                }
                self.belt_pending.remove(&seq);
                self.pending.remove(&seq);
                s.belt_feedback.finish(
                    pending.ticket,
                    crate::action_feedback::State::Finished(result),
                );
                if s.belt_feedback
                    .latest()
                    .is_none_or(|e| e.id != pending.ticket)
                {
                    return Ok(());
                }
                if result.is_ok() {
                    s.emit_sfx(2);
                    s.set_status("Tramo LAN confirmado; consulta el resultado detallado");
                } else {
                    s.set_status("Tramo LAN rechazado; consulta el motivo detallado");
                }
                Ok(())
            }
            Packet::Ack { seq, ok } if self.ready => {
                if self.belt_pending.contains_key(&seq) {
                    return Err("Falta resultado detallado del tramo".into());
                }
                if !self.pending.remove(&seq) {
                    return Ok(());
                }
                if ok {
                    s.emit_sfx(2);
                    s.set_status("Acción LAN confirmada por el anfitrión");
                } else {
                    s.set_status(
                        "Acción LAN rechazada: estado/modo cambió, destino ocupado, nivel o materiales; revisa y reintenta",
                    )
                };
                Ok(())
            }
            Packet::Error(e) => Err(e),
            _ => Err("Paquete de anfitrión no válido".into()),
        }
    }
    pub(super) fn send_client(&mut self, s: &mut Session, input: &FrameInput) {
        // Camera-relative controls are transformed to world axes before transmission.
        if self.last_send.elapsed() >= Duration::from_millis(40) {
            let (mut x, mut y) = if s.remote_engineer.is_some() {
                (input.move_x, input.move_y)
            } else {
                (0., 0.)
            };
            if s.cam.projection == crate::Projection::Orbit3D {
                let (sin, cos) = s.cam.yaw.sin_cos();
                (x, y) = (x * cos - y * sin, x * sin + y * cos);
            }
            let len = x.hypot(y).max(1.);
            self.seq = self.seq.wrapping_add(1);
            if self.peer.as_ref().is_some_and(|p| {
                p.send(Packet::Move {
                    seq: self.seq,
                    x: x / len,
                    y: y / len,
                })
            }) {
                self.last_send = Instant::now()
            }
        }
        let commands = std::mem::take(&mut s.lan_commands);
        if s.remote_engineer.is_none() {
            for c in commands {
                super::belt_results::not_sent(s, c);
            }
            return;
        }
        for (index, c) in commands.iter().copied().enumerate() {
            if self.pending.len() >= 32 {
                for &c in &commands[index..] {
                    super::belt_results::not_sent(s, c);
                }
                s.set_status("LAN: 32 acciones sin confirmar; espera y revisa antes de repetir");
                break;
            }
            self.seq = self.seq.wrapping_add(1);
            let tracked = super::belt_results::action(c).ok().map(|action| {
                let ticket = s.belt_feedback.start(action.kind());
                super::belt_results::Pending { ticket, action }
            });
            if !self.peer.as_ref().is_some_and(|p| {
                p.send(Packet::Request {
                    seq: self.seq,
                    command: c,
                })
            }) {
                if let Some(p) = tracked {
                    s.belt_feedback
                        .finish(p.ticket, crate::action_feedback::State::NotSent);
                }
                for &c in &commands[index + 1..] {
                    super::belt_results::not_sent(s, c);
                }
                s.set_status("Cola LAN llena: la acción no se reenvía; revisa y repite");
                break;
            } else {
                self.pending.insert(self.seq);
                if let Some(p) = tracked {
                    self.belt_pending.insert(self.seq, p);
                }
            }
        }
    }
}
