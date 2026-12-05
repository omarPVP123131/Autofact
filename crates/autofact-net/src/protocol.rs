//! Strict framing payloads. Decode validates sizes, enums, floats and trailing bytes.
use crate::Setting;
pub const VERSION: u16 = 2;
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
    Build {
        kind: u8,
        x: i32,
        y: i32,
        dir: u8,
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
pub fn encode(p: &Packet) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    match p {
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
            host,
            guest,
            paused,
            costs,
            world,
        } => {
            o.push(4);
            o.extend(tick.to_le_bytes());
            pose(&mut o, *host);
            pose(&mut o, *guest);
            o.extend([*paused as u8, *costs as u8]);
            text(&mut o, world)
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
    decode(&o)?;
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
                _ => return Err("Comando desconocido".into()),
            };
            Packet::Request { seq, command }
        }
        4 => Packet::Snapshot {
            tick: r.u64()?,
            host: r.pose()?,
            guest: r.pose()?,
            paused: r.boolean()?,
            costs: r.boolean()?,
            world: r.text(MAX_FRAME - 48)?,
        },
        5 => Packet::Ack {
            seq: r.u64()?,
            ok: r.boolean()?,
        },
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
mod tests {
    use super::*;
    #[test]
    fn strict_roundtrip_and_every_truncation() {
        for p in [
            Packet::Hello(VERSION),
            Packet::Ping(123),
            Packet::Pong(123),
            Packet::Request {
                seq: 3,
                command: Command::Configure {
                    kind: 7,
                    x: -10,
                    y: 10,
                    setting: Setting::Recipe,
                    expected: 0,
                    value: 2,
                },
            },
            Packet::Move {
                seq: 9,
                x: -1.,
                y: 0.5,
            },
            Packet::Request {
                seq: 2,
                command: Command::Build {
                    kind: 6,
                    x: -9,
                    y: 30,
                    dir: 2,
                },
            },
            Packet::Snapshot {
                tick: 4,
                host: Pose::default(),
                guest: Pose::default(),
                paused: true,
                costs: false,
                world: "# fábrica ñ".into(),
            },
            Packet::Ack { seq: 4, ok: false },
            Packet::Error("Llena".into()),
        ] {
            let b = encode(&p).unwrap();
            assert_eq!(decode(&b).unwrap(), p);
            for n in 0..b.len() {
                assert!(decode(&b[..n]).is_err())
            }
            let mut extra = b;
            extra.push(0);
            assert!(decode(&extra).is_err())
        }
    }
    #[test]
    fn rejects_nan_bad_axes_kinds_and_unbounded_world() {
        assert!(encode(&Packet::Move {
            seq: 0,
            x: f32::NAN,
            y: 0.
        })
        .is_err());
        assert!(encode(&Packet::Move {
            seq: 0,
            x: 2.,
            y: 0.
        })
        .is_err());
        assert!(encode(&Packet::Request {
            seq: 1,
            command: Command::Build {
                kind: 255,
                x: 0,
                y: 0,
                dir: 0
            }
        })
        .is_err());
        assert!(decode(&vec![1; MAX_FRAME + 1]).is_err());
    }
}

#[cfg(test)]
mod setting_tests {
    use super::*;
    #[test]
    fn every_setting_value_kind_truncation_and_trailing_byte_is_checked() {
        for setting in [
            Setting::Direction,
            Setting::Filter,
            Setting::SmelterMode,
            Setting::Recipe,
            Setting::UndergroundExit,
            Setting::Enabled,
        ] {
            for value in 0..=255 {
                let p = Packet::Request {
                    seq: 1,
                    command: Command::Configure {
                        kind: 7,
                        x: 10,
                        y: -10,
                        setting,
                        expected: 0,
                        value,
                    },
                };
                assert_eq!(encode(&p).is_ok(), setting.valid(value));
                if let Ok(bytes) = encode(&p) {
                    assert_eq!(decode(&bytes).unwrap(), p);
                    for n in 0..bytes.len() {
                        assert!(decode(&bytes[..n]).is_err());
                    }
                    let mut extra = bytes;
                    extra.push(0);
                    assert!(decode(&extra).is_err());
                }
            }
        }
        assert!(Setting::from_wire(0).is_err());
        assert!(Setting::from_wire(7).is_err());
        assert!(encode(&Packet::Request {
            seq: 1,
            command: Command::Configure {
                kind: 255,
                x: 0,
                y: 0,
                setting: Setting::Enabled,
                expected: 0,
                value: 1
            }
        })
        .is_err());
        assert!(encode(&Packet::Request {
            seq: 1,
            command: Command::Configure {
                kind: 7,
                x: 0,
                y: 0,
                setting: Setting::Recipe,
                expected: 255,
                value: 1
            }
        })
        .is_err());
    }
}
