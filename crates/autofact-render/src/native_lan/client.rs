//! Client replicas never tick the factory or write the local save slot.
use super::*;
impl NativeLan {
    pub(super) fn client_packet(&mut self, s: &mut Session, p: Packet) -> Result<(), String> {
        match p {
            Packet::Hello(v) if v == VERSION && !self.ready => {
                self.ready = true;
                self.status = "LAN · invitado · 2/2 ingenieros".into();
                Ok(())
            }
            Packet::Snapshot {
                tick,
                host,
                guest,
                paused,
                costs,
                world,
            } if self.ready => {
                if tick >= self.tick {
                    s.world.load_from_str(&world)?;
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
                    s.remote_engineer = Some(remote(host));
                }
                Ok(())
            }
            Packet::Pong(n) if self.ready => {
                self.receive_probe(n);
                Ok(())
            }
            Packet::Hello(_) => Err(format!(
                "Protocolo LAN incompatible; ambos deben usar versión {VERSION}"
            )),
            Packet::Ack { ok, .. } if self.ready => {
                if ok {
                    s.emit_sfx(2);
                    s.set_status("Acción LAN confirmada por el anfitrión");
                } else {
                    s.set_status(
                        "Acción LAN rechazada: estado cambió, máquina ocupada, nivel o recursos; revisa y reintenta",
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
            let (mut x, mut y) = (input.move_x, input.move_y);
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
        if s.remote_engineer.is_none() {
            s.lan_commands.clear();
            return;
        }
        for c in std::mem::take(&mut s.lan_commands) {
            self.seq = self.seq.wrapping_add(1);
            if !self.peer.as_ref().is_some_and(|p| {
                p.send(Packet::Request {
                    seq: self.seq,
                    command: c,
                })
            }) {
                s.set_status("Cola LAN llena: la acción no se reenvía; revisa y repite");
                break;
            }
        }
    }
}
