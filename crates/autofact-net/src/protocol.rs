//! Strict framing payloads. Decode validates sizes, enums, floats and trailing bytes.
use crate::{BeltRemovalRequest, BeltRouteRequest, MachineSettings, Setting};
pub const VERSION: u16 = 9;
pub const MAX_FRAME: usize = 1024 * 1024;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub phase: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    BeltRemoval(BeltRemovalRequest),
    BeltRoute(BeltRouteRequest),
    Paste {
        x: i32,
        y: i32,
        expected: MachineSettings,
        value: MachineSettings,
    },
    Build {
        kind: u8,
        x: i32,
        y: i32,
        dir: u8,
    },
    Craft {
        recipe: u8,
    },
    CancelCraft {
        slot: u8,
        expected: u64,
    },
    Inventory {
        kind: u8,
        x: i32,
        y: i32,
        deposit: bool,
    },
    ClaimCargo,
    Research {
        kind: u8,
        x: i32,
        y: i32,
        expected: u8,
        tech: u8,
    },
    Machine {
        operation: u8,
        kind: u8,
        x: i32,
        y: i32,
    },
    Demolish {
        x: i32,
        y: i32,
    },
    Configure {
        kind: u8,
        x: i32,
        y: i32,
        setting: Setting,
        expected: u8,
        value: u8,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Packet {
    Live(crate::LiveState),
    BeltResult {
        seq: u64,
        result: crate::BeltResult,
    },
    Resync,
    Delta {
        base_tick: u64,
        tick: u64,
        topology: u64,
        host: Pose,
        guest: Pose,
        paused: bool,
        costs: bool,
        patch: crate::delta::Patch,
    },
    Hello(u16),
    Ping(u64),
    Pong(u64),
    Move {
        seq: u64,
        x: f32,
        y: f32,
    },
    Request {
        seq: u64,
        command: Command,
    },
    Snapshot {
        tick: u64,
        topology: u64,
        host: Pose,
        guest: Pose,
        paused: bool,
        costs: bool,
        world: String,
    },
    Ack {
        seq: u64,
        ok: bool,
    },
    Error(String),
}
fn finite(f: f32) -> bool {
    f.is_finite() && f.abs() <= 100_000_000.
}
struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if n > self.0.len() {
            return Err("Trama truncada".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, String> {
        let n = i32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if n.unsigned_abs() > 1_000_000 {
            return Err("Coordenada fuera de rango".into());
        }
        Ok(n)
    }
    fn f32(&mut self) -> Result<f32, String> {
        let f = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if !finite(f) {
            return Err("Flotante inválido".into());
        }
        Ok(f)
    }
    fn boolean(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Booleano inválido".into()),
        }
    }
    fn pose(&mut self) -> Result<Pose, String> {
        Ok(Pose {
            x: self.f32()?,
            y: self.f32()?,
            angle: self.f32()?,
            phase: self.f32()?,
        })
    }
    fn text(&mut self, max: usize) -> Result<String, String> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize;
        if n > max {
            return Err("Texto demasiado grande".into());
        }
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "UTF-8 inválido".into())
    }
}
fn pose(out: &mut Vec<u8>, p: Pose) {
    for f in [p.x, p.y, p.angle, p.phase] {
        out.extend(f.to_le_bytes())
    }
}
fn text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_le_bytes());
    out.extend(s.as_bytes())
}
/// Snapshot wire header (tag + tick + topology + 2 poses + flags + UTF-8 length).
pub const SNAPSHOT_HEADER: usize = 55;
pub fn snapshot_size(world_bytes: usize) -> Result<usize, String> {
    world_bytes
        .checked_add(SNAPSHOT_HEADER)
        .filter(|n| *n <= MAX_FRAME)
        .ok_or_else(|| "Fábrica supera límite LAN de 1 MiB".into())
}
pub fn encode(p: &Packet) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    match p {
        Packet::Live(s) => {
            if !s.valid() {
                return Err("Estado de movimiento/reloj inválido".into());
            }
            o.push(12);
            o.extend(s.frame.to_le_bytes());
            o.extend(s.move_ack.to_le_bytes());
            pose(&mut o, s.host);
            pose(&mut o, s.guest);
            for x in s.velocity {
                o.extend(x.to_le_bytes());
            }
            o.push(s.solar_mode);
            o.extend(s.solar_phase.to_le_bytes());
            o.extend(s.sim_time.to_le_bytes());
            o.push(s.paused as u8);
        }
        Packet::Resync => o.push(10),
        Packet::Delta {
            base_tick,
            tick,
            topology,
            host,
            guest,
            paused,
            costs,
            patch,
        } => {
            if !patch.valid() {
                return Err("Delta inválido".into());
            }
            o.push(9);
            o.extend(base_tick.to_le_bytes());
            o.extend(tick.to_le_bytes());
            o.extend(topology.to_le_bytes());
            pose(&mut o, *host);
            pose(&mut o, *guest);
            o.extend([*paused as u8, *costs as u8]);
            o.extend(patch.base.to_le_bytes());
            o.extend(patch.result.to_le_bytes());
            o.extend(patch.lines.to_le_bytes());
            o.extend((patch.changes.len() as u32).to_le_bytes());
            for (i, s) in &patch.changes {
                o.extend(i.to_le_bytes());
                text(&mut o, s);
            }
        }
        Packet::Hello(v) => {
            o.push(1);
            o.extend(v.to_le_bytes())
        }
        Packet::Ping(n) | Packet::Pong(n) => {
            o.push(if matches!(p, Packet::Ping(_)) { 7 } else { 8 });
            o.extend(n.to_le_bytes());
        }
        Packet::Move { seq, x, y } => {
            o.push(2);
            o.extend(seq.to_le_bytes());
            o.extend(x.to_le_bytes());
            o.extend(y.to_le_bytes())
        }
        Packet::Request { seq, command } => {
            o.push(3);
            o.extend(seq.to_le_bytes());
            match command {
                Command::BeltRemoval(r) => {
                    if !r.valid() {
                        return Err("Retirada LAN inválida".into());
                    }
                    o.push(12);
                    for v in [
                        r.route.start.0,
                        r.route.start.1,
                        r.route.end.0,
                        r.route.end.1,
                    ] {
                        o.extend(v.to_le_bytes());
                    }
                    o.extend([r.route.vertical_first as u8, r.route.costs as u8]);
                    o.extend(r.revision.to_le_bytes());
                    o.extend(r.expected);
                }
                Command::BeltRoute(r) => {
                    if !r.valid() {
                        return Err("Tramo LAN inválido (máximo 64 celdas)".into());
                    }
                    o.push(11);
                    for v in [r.start.0, r.start.1, r.end.0, r.end.1] {
                        o.extend(v.to_le_bytes());
                    }
                    o.extend([r.dir, r.vertical_first as u8, r.costs as u8]);
                }
                Command::Paste {
                    x,
                    y,
                    expected,
                    value,
                } => {
                    let expected = expected.to_wire()?;
                    let value = value.to_wire()?;
                    if expected[0] != value[0] {
                        return Err("Máquinas incompatibles".into());
                    }
                    o.push(10);
                    o.extend(expected);
                    o.extend(value);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes());
                }
                Command::Craft { recipe } => o.extend([4, *recipe]),
                Command::CancelCraft { slot, expected } => {
                    o.extend([5, *slot]);
                    o.extend(expected.to_le_bytes());
                }
                Command::Inventory {
                    kind,
                    x,
                    y,
                    deposit,
                } => {
                    o.extend([6, *kind, *deposit as u8]);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes());
                }
                Command::ClaimCargo => o.push(7),
                Command::Research {
                    kind,
                    x,
                    y,
                    expected,
                    tech,
                } => {
                    o.extend([8, *kind, *expected, *tech]);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes());
                }
                Command::Machine {
                    operation,
                    kind,
                    x,
                    y,
                } => {
                    o.extend([9, *operation, *kind]);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes());
                }
                Command::Build { kind, x, y, dir } => {
                    o.extend([1, *kind, *dir]);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes())
                }
                Command::Configure {
                    kind,
                    x,
                    y,
                    setting,
                    expected,
                    value,
                } => {
                    o.extend([3, *kind, *setting as u8, *expected, *value]);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes());
                }
                Command::Demolish { x, y } => {
                    o.push(2);
                    o.extend(x.to_le_bytes());
                    o.extend(y.to_le_bytes())
                }
            }
        }
        Packet::Snapshot {
            tick,
            topology,
            host,
            guest,
            paused,
            costs,
            world,
        } => {
            o.push(4);
            o.extend(tick.to_le_bytes());
            o.extend(topology.to_le_bytes());
            pose(&mut o, *host);
            pose(&mut o, *guest);
            o.extend([*paused as u8, *costs as u8]);
            text(&mut o, world)
        }
        Packet::BeltResult { seq, result } => {
            o.push(11);
            o.extend(seq.to_le_bytes());
            result.encode(&mut o)?;
        }
        Packet::Ack { seq, ok } => {
            o.push(5);
            o.extend(seq.to_le_bytes());
            o.push(*ok as u8)
        }
        Packet::Error(e) => {
            o.push(6);
            text(&mut o, e)
        }
    }
    if o.len() > MAX_FRAME {
        return Err("Fábrica supera límite LAN de 1 MiB".into());
    }
    match p {
        Packet::Snapshot { host, guest, .. } | Packet::Delta { host, guest, .. } => {
            if [
                host.x,
                host.y,
                host.angle,
                host.phase,
                guest.x,
                guest.y,
                guest.angle,
                guest.phase,
            ]
            .into_iter()
            .any(|v| !finite(v))
            {
                return Err("Flotante inválido".into());
            }
        }
        _ => {
            decode(&o)?;
        }
    }
    Ok(o)
}
pub fn decode(bytes: &[u8]) -> Result<Packet, String> {
    if bytes.is_empty() || bytes.len() > MAX_FRAME {
        return Err("Longitud de trama inválida".into());
    }
    let mut r = Reader(bytes);
    let p = match r.u8()? {
        1 => Packet::Hello(r.u16()?),
        2 => {
            let seq = r.u64()?;
            let x = r.f32()?;
            let y = r.f32()?;
            if x.abs() > 1. || y.abs() > 1. {
                return Err("Movimiento fuera de rango".into());
            }
            Packet::Move { seq, x, y }
        }
        3 => {
            let seq = r.u64()?;
            let command = match r.u8()? {
                1 => {
                    let kind = r.u8()?;
                    let dir = r.u8()?;
                    if !(1..=11).contains(&kind) && kind != 14 || dir > 3 {
                        return Err("Construcción inválida".into());
                    }
                    Command::Build {
                        kind,
                        x: r.i32()?,
                        y: r.i32()?,
                        dir,
                    }
                }
                2 => Command::Demolish {
                    x: r.i32()?,
                    y: r.i32()?,
                },
                3 => {
                    let kind = r.u8()?;
                    let setting = Setting::from_wire(r.u8()?)?;
                    let expected = r.u8()?;
                    let value = r.u8()?;
                    if (!(1..=11).contains(&kind) && kind != 14)
                        || !setting.valid(expected)
                        || !setting.valid(value)
                    {
                        return Err("Ajuste LAN inválido".into());
                    }
                    Command::Configure {
                        kind,
                        x: r.i32()?,
                        y: r.i32()?,
                        setting,
                        expected,
                        value,
                    }
                }
                4 => {
                    let recipe = r.u8()?;
                    if recipe >= 6 {
                        return Err("Receta manual inválida".into());
                    }
                    Command::Craft { recipe }
                }
                5 => {
                    let slot = r.u8()?;
                    if slot >= 64 {
                        return Err("Ranura inválida".into());
                    }
                    Command::CancelCraft {
                        slot,
                        expected: r.u64()?,
                    }
                }
                6 => {
                    let kind = r.u8()?;
                    if !(1..=11).contains(&kind) && kind != 14 {
                        return Err("Tipo inválido".into());
                    }
                    Command::Inventory {
                        kind,
                        deposit: r.boolean()?,
                        x: r.i32()?,
                        y: r.i32()?,
                    }
                }
                7 => Command::ClaimCargo,
                8 => {
                    let kind = r.u8()?;
                    let expected = r.u8()?;
                    let tech = r.u8()?;
                    if ![0, 9].contains(&kind)
                        || ![expected, tech].into_iter().all(|v| v < 4 || v == 255)
                    {
                        return Err("Proyecto LAN inválido".into());
                    }
                    Command::Research {
                        kind,
                        x: r.i32()?,
                        y: r.i32()?,
                        expected,
                        tech,
                    }
                }
                9 => {
                    let operation = r.u8()?;
                    let kind = r.u8()?;
                    if !(1..=4).contains(&operation)
                        || !(kind == 0 || (1..=11).contains(&kind) || kind == 14)
                    {
                        return Err("Operación LAN inválida".into());
                    }
                    Command::Machine {
                        operation,
                        kind,
                        x: r.i32()?,
                        y: r.i32()?,
                    }
                }
                10 => {
                    let expected =
                        MachineSettings::from_wire([r.u8()?, r.u8()?, r.u8()?, r.u8()?])?;
                    let value = MachineSettings::from_wire([r.u8()?, r.u8()?, r.u8()?, r.u8()?])?;
                    if expected.to_wire()?[0] != value.to_wire()?[0] {
                        return Err("Máquinas incompatibles".into());
                    }
                    Command::Paste {
                        x: r.i32()?,
                        y: r.i32()?,
                        expected,
                        value,
                    }
                }
                12 => {
                    let route = BeltRouteRequest {
                        start: (r.i32()?, r.i32()?),
                        end: (r.i32()?, r.i32()?),
                        dir: 0,
                        vertical_first: r.boolean()?,
                        costs: r.boolean()?,
                    };
                    let revision = r.u64()?;
                    let expected = r.take(64)?.try_into().unwrap();
                    let intent = BeltRemovalRequest {
                        route,
                        revision,
                        expected,
                    };
                    if !intent.valid() {
                        return Err("Retirada LAN inválida".into());
                    }
                    Command::BeltRemoval(intent)
                }
                11 => {
                    let intent = BeltRouteRequest {
                        start: (r.i32()?, r.i32()?),
                        end: (r.i32()?, r.i32()?),
                        dir: r.u8()?,
                        vertical_first: r.boolean()?,
                        costs: r.boolean()?,
                    };
                    if !intent.valid() {
                        return Err("Tramo LAN inválido (máximo 64 celdas)".into());
                    }
                    Command::BeltRoute(intent)
                }
                _ => return Err("Comando desconocido".into()),
            };
            Packet::Request { seq, command }
        }
        4 => Packet::Snapshot {
            tick: r.u64()?,
            topology: r.u64()?,
            host: r.pose()?,
            guest: r.pose()?,
            paused: r.boolean()?,
            costs: r.boolean()?,
            world: r.text(MAX_FRAME - SNAPSHOT_HEADER)?,
        },
        5 => Packet::Ack {
            seq: r.u64()?,
            ok: r.boolean()?,
        },
        9 => {
            let base_tick = r.u64()?;
            let tick = r.u64()?;
            let topology = r.u64()?;
            let host = r.pose()?;
            let guest = r.pose()?;
            let paused = r.boolean()?;
            let costs = r.boolean()?;
            let base = r.u64()?;
            let result = r.u64()?;
            let lines = r.u32()?;
            let n = r.u32()? as usize;
            if n > crate::delta::MAX_LINES || n > r.0.len() / 8 {
                return Err("Cambios delta excedidos".into());
            }
            let mut changes = Vec::with_capacity(n);
            for _ in 0..n {
                changes.push((r.u32()?, r.text(MAX_FRAME)?));
            }
            let patch = crate::delta::Patch {
                base,
                result,
                lines,
                changes,
            };
            if !patch.valid() {
                return Err("Delta inválido".into());
            }
            Packet::Delta {
                base_tick,
                tick,
                topology,
                host,
                guest,
                paused,
                costs,
                patch,
            }
        }
        11 => {
            let seq = r.u64()?;
            let n = r.0.len();
            let result = crate::BeltResult::decode(r.take(n)?)?;
            Packet::BeltResult { seq, result }
        }
        12 => {
            let s = crate::LiveState {
                frame: r.u64()?,
                move_ack: r.u64()?,
                host: r.pose()?,
                guest: r.pose()?,
                velocity: [r.f32()?, r.f32()?],
                solar_mode: r.u8()?,
                solar_phase: r.f32()?,
                sim_time: r.f32()?,
                paused: r.boolean()?,
            };
            if !s.valid() {
                return Err("Estado de movimiento/reloj inválido".into());
            }
            Packet::Live(s)
        }
        10 => Packet::Resync,
        6 => Packet::Error(r.text(256)?),
        7 => Packet::Ping(r.u64()?),
        8 => Packet::Pong(r.u64()?),
        _ => return Err("Paquete desconocido".into()),
    };
    if !r.0.is_empty() {
        return Err("Bytes sobrantes".into());
    }
    Ok(p)
}
#[cfg(test)]
#[path = "protocol_tests.rs"]
mod protocol_tests;
