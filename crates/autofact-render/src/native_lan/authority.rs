//! Authority validation: no client-supplied world, player position, costs or clock.
use super::*;
use autofact_net::Command;
impl NativeLan {
    pub(super) fn host_packet(&mut self, s: &mut Session, p: Packet) -> Result<(), String> {
        if !self.ready {
            return match p {
                Packet::Hello(v) if v == VERSION => {
                    let mut guest = Session::new(
                        crate::World::new(),
                        HudConfig::from_preset("immersive"),
                        1100,
                        820,
                    );
                    guest.player_x = s.player_x + 32.;
                    guest.player_y = s.player_y;
                    self.guest = Some(Box::new(guest));
                    self.ready = true;
                    self.last_send = Instant::now() - Duration::from_secs(1);
                    self.status = "LAN · anfitrión · 2/2 ingenieros".into();
                    self.peer.as_ref().unwrap().send(Packet::Hello(VERSION));
                    Ok(())
                }
                _ => Err(format!(
                    "Protocolo LAN incompatible; ambos deben usar versión {VERSION}"
                )),
            };
        }
        match p {
            Packet::Resync => {
                self.replication.base = None;
                self.metrics.resync += 1;
                Ok(())
            }
            Packet::Ping(n) => {
                self.peer.as_ref().unwrap().send(Packet::Pong(n));
                Ok(())
            }
            Packet::Move { seq, x, y } => {
                if seq > self.last_seq {
                    self.last_seq = seq;
                    self.movement = (x, y);
                    if x == 0. && y == 0. {
                        if let Some(g) = &mut self.guest {
                            g.player_vx = 0.;
                            g.player_vy = 0.;
                        }
                    }
                    self.last_move = Instant::now()
                }
                Ok(())
            }
            Packet::Request { seq, command } => {
                if seq <= self.last_seq {
                    return Ok(());
                }
                self.last_seq = seq;
                if let Some(kind) = super::belt_results::kind(command) {
                    let result = super::belt_results::execute(s, command);
                    if result.is_ok() {
                        s.emit_sfx(2);
                    }
                    self.peer.as_ref().unwrap().send(Packet::BeltResult {
                        seq,
                        result: super::belt_results::to_wire(kind, result),
                    });
                    return Ok(());
                }
                let ok = apply_command(s, command);
                if ok {
                    s.emit_sfx(2)
                }
                self.peer.as_ref().unwrap().send(Packet::Ack { seq, ok });
                Ok(())
            }
            _ => Err("El cliente envió un paquete no autorizado".into()),
        }
    }
    pub(super) fn move_guest(&mut self, s: &mut Session, dt: f32) {
        let Some(g) = &mut self.guest else { return };
        let (x, y) = if self.last_move.elapsed() < Duration::from_millis(350) {
            self.movement
        } else {
            (0., 0.)
        };
        g.paused = s.paused;
        std::mem::swap(&mut g.world, &mut s.world);
        g.advance_remote_engineer(
            dt,
            &FrameInput {
                move_x: x,
                move_y: y,
                ..Default::default()
            },
        );
        std::mem::swap(&mut g.world, &mut s.world);
        s.remote_engineer = Some(remote(pose(g)));
    }
}
fn kind(n: u8) -> Option<crate::BuildKind> {
    use crate::BuildKind::*;
    Some(match n {
        1 => Belt,
        2 => Underground,
        3 => Inserter,
        4 => Splitter,
        5 => Miner,
        6 => Smelter,
        7 => Assembler,
        8 => Silo,
        9 => Lab,
        10 => PowerPole,
        11 => CoalGenerator,
        14 => Depot,
        _ => return None,
    })
}
fn dir(n: u8) -> crate::Dir {
    [
        crate::Dir::North,
        crate::Dir::East,
        crate::Dir::South,
        crate::Dir::West,
    ][n as usize % 4]
}
pub(super) fn apply_command(s: &mut Session, c: Command) -> bool {
    match c {
        Command::BeltRemoval(r) => super::belt_removal::apply(s, r),
        Command::BeltRoute(r) => super::belt_routes::apply(s, r),
        Command::Build {
            kind: n,
            x,
            y,
            dir: d,
        } => {
            let Some(k) = kind(n) else { return false };
            s.world
                .build_structure(k, x, y, dir(d), s.build_mode)
                .is_ok()
        }
        Command::Demolish { x, y } => s.world.demolish_at(x, y, s.build_mode).is_some(),
        Command::Paste { .. } => super::paste::apply(s, c),
        Command::Configure { .. } => super::configuration::apply(s, c),
        Command::Research { .. } | Command::Machine { .. } => super::cooperation::apply(s, c),
        _ => super::inventory::apply(s, c),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn construction_uses_authority_costs_and_shared_factory() {
        let mut s = Session::new(
            crate::World::new(),
            HudConfig::from_preset("immersive"),
            800,
            600,
        );
        s.build_mode = crate::BuildMode::Cost;
        s.world.backpack = Default::default();
        let c = Command::Build {
            kind: 1,
            x: 10,
            y: 10,
            dir: 1,
        };
        assert!(!apply_command(&mut s, c));
        assert!(s.world.belt_at(10, 10).is_none());
        s.build_mode = crate::BuildMode::Sandbox;
        assert!(apply_command(&mut s, c));
        assert!(s.world.belt_at(10, 10).is_some());
        assert!(apply_command(&mut s, Command::Demolish { x: 10, y: 10 }));
        assert!(s.world.belt_at(10, 10).is_none());
        assert!(!apply_command(
            &mut s,
            Command::Build {
                kind: 255,
                x: 10,
                y: 10,
                dir: 0
            }
        ));
    }
}
