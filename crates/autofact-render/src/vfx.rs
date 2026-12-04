//! Efectos visuales ligeros (partículas, haz de construcción, rebote al colocar y pulsos).
//!
//! 100 % desacoplado de `autofact-core`: no altera el determinismo de la simulación
//! y usa buffers acotados sin reservas dinámicas por fotograma.

use std::collections::BTreeMap;

const MAX_PARTICLES: usize = 192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    Dust,
    Spark,
    Ember,
    Smoke,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub lifetime: f32,
    pub size: f32,
    pub color: u32,
    pub kind: ParticleKind,
}

#[derive(Clone, Copy, Debug)]
pub struct LaserBeam {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub age: f32,
    pub duration: f32,
    pub color: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct FloatingTag {
    pub wx: f32,
    pub wy: f32,
    pub age: f32,
    pub duration: f32,
    pub color: u32,
    pub plus_one: bool,
}

pub struct VfxState {
    pub particles: Vec<Particle>,
    pub beam: Option<LaserBeam>,
    pub pop_anims: BTreeMap<(i32, i32), f32>,
    pub silo_pulses: BTreeMap<(i32, i32), f32>,
    pub floating_tags: Vec<FloatingTag>,
    rng_state: u32,
    ambient_acc: f32,
}

impl Default for VfxState {
    fn default() -> Self {
        Self::new()
    }
}

impl VfxState {
    pub fn new() -> Self {
        VfxState {
            particles: Vec::with_capacity(MAX_PARTICLES),
            beam: None,
            pop_anims: BTreeMap::new(),
            silo_pulses: BTreeMap::new(),
            floating_tags: Vec::with_capacity(24),
            rng_state: 0xA070_FAC7,
            ambient_acc: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.beam = None;
        self.pop_anims.clear();
        self.silo_pulses.clear();
        self.floating_tags.clear();
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x & 0x00FF_FFFF) as f32 / 16_777_215.0
    }

    #[inline]
    fn rand_signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    fn push_particle(&mut self, p: Particle) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.swap_remove(0);
        }
        self.particles.push(p);
    }

    pub fn spawn_footstep_dust(&mut self, wx: f32, wy: f32, move_dx: f32, move_dy: f32) {
        for _ in 0..2 {
            let jx = self.rand_signed() * 4.0;
            let jy = self.rand_signed() * 4.0;
            let vx = -move_dx * 16.0 + self.rand_signed() * 10.0;
            let vy = -move_dy * 16.0 + self.rand_signed() * 10.0 - 4.0;
            let lifetime = 0.34 + self.next_f32() * 0.18;
            let size = 2.2 + self.next_f32() * 1.6;
            let p = Particle {
                x: wx + jx,
                y: wy + jy,
                vx,
                vy,
                age: 0.0,
                lifetime,
                size,
                color: 0xA89F91,
                kind: ParticleKind::Dust,
            };
            self.push_particle(p);
        }
    }

    pub fn trigger_build_fx(
        &mut self,
        from_x: f32,
        from_y: f32,
        target_wx: f32,
        target_wy: f32,
        anchor: (i32, i32),
        is_demolish: bool,
    ) {
        let beam_col = if is_demolish { 0xFF6B4A } else { 0x38F2D6 };
        self.beam = Some(LaserBeam {
            x0: from_x,
            y0: from_y,
            x1: target_wx,
            y1: target_wy,
            age: 0.0,
            duration: 0.18,
            color: beam_col,
        });

        if !is_demolish {
            self.pop_anims.insert(anchor, 0.0);
        }

        let spark_count = if is_demolish { 14 } else { 10 };
        for _ in 0..spark_count {
            let ang = self.next_f32() * std::f32::consts::TAU;
            let spd = 28.0 + self.next_f32() * 62.0;
            let col = if is_demolish {
                if self.next_f32() > 0.4 {
                    0xFF9442
                } else {
                    0xFF525E
                }
            } else if self.next_f32() > 0.35 {
                0x5EF7FF
            } else {
                0xFFE082
            };
            let px = target_wx + self.rand_signed() * 5.0;
            let py = target_wy + self.rand_signed() * 5.0;
            let lifetime = 0.24 + self.next_f32() * 0.20;
            let size = 2.0 + self.next_f32() * 1.5;
            let p = Particle {
                x: px,
                y: py,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                age: 0.0,
                lifetime,
                size,
                color: col,
                kind: ParticleKind::Spark,
            };
            self.push_particle(p);
        }
    }

    /// Chispas mecánicas cortas de llave/trinquete al reorientar cintas Smart, rotar o usar Pipeta (`Q`),
    /// sin disparar el haz largo de construcción.
    pub fn trigger_wrench_fx(&mut self, target_wx: f32, target_wy: f32, anchor: (i32, i32)) {
        self.pop_anims.insert(anchor, 0.08);
        for _ in 0..7 {
            let ang = self.next_f32() * std::f32::consts::TAU;
            let spd = 22.0 + self.next_f32() * 44.0;
            let col = if self.next_f32() > 0.42 {
                0xFFD466
            } else {
                0x6CF4FF
            };
            let p = Particle {
                x: target_wx + self.rand_signed() * 4.0,
                y: target_wy + self.rand_signed() * 4.0,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                age: 0.0,
                lifetime: 0.16 + self.next_f32() * 0.14,
                size: 1.7 + self.next_f32() * 1.2,
                color: col,
                kind: ParticleKind::Spark,
            };
            self.push_particle(p);
        }
    }

    pub fn trigger_silo_delivery(&mut self, cx: i32, cy: i32, cell_px: f32) {
        self.silo_pulses.insert((cx, cy), 0.0);
        if self.floating_tags.len() < 20 {
            self.floating_tags.push(FloatingTag {
                wx: (cx as f32 + 0.5) * cell_px,
                wy: (cy as f32 + 0.2) * cell_px,
                age: 0.0,
                duration: 0.85,
                color: 0x58F7B2,
                plus_one: true,
            });
        }
    }

    pub fn emit_machine_ambient(
        &mut self,
        dt: f32,
        active_smelters: &[(f32, f32)],
        active_miners: &[(f32, f32)],
    ) {
        self.ambient_acc += dt;
        if self.ambient_acc < 0.075 {
            return;
        }
        self.ambient_acc = 0.0;

        for &(sx, sy) in active_smelters {
            if self.next_f32() < 0.65 {
                let col = if self.next_f32() > 0.45 {
                    0xFFA73B
                } else {
                    0xFFD56B
                };
                let px = sx + self.rand_signed() * 9.0;
                let py = sy + self.rand_signed() * 7.0;
                let vx = self.rand_signed() * 9.0 + 4.0;
                let vy = -22.0 - self.next_f32() * 20.0;
                let lifetime = 0.65 + self.next_f32() * 0.45;
                let size = 2.0 + self.next_f32() * 1.4;
                let p = Particle {
                    x: px,
                    y: py,
                    vx,
                    vy,
                    age: 0.0,
                    lifetime,
                    size,
                    color: col,
                    kind: ParticleKind::Ember,
                };
                self.push_particle(p);
            }
            if self.next_f32() < 0.35 {
                let px = sx + self.rand_signed() * 7.0;
                let vx = 6.0 + self.rand_signed() * 5.0;
                let vy = -14.0 - self.next_f32() * 8.0;
                let lifetime = 0.90 + self.next_f32() * 0.40;
                let size = 3.6 + self.next_f32() * 2.5;
                let p = Particle {
                    x: px,
                    y: sy - 6.0,
                    vx,
                    vy,
                    age: 0.0,
                    lifetime,
                    size,
                    color: 0x7E746C,
                    kind: ParticleKind::Smoke,
                };
                self.push_particle(p);
            }
        }

        for &(mx, my) in active_miners {
            if self.next_f32() < 0.35 {
                let ang = self.next_f32() * std::f32::consts::TAU;
                let spd = 18.0 + self.next_f32() * 28.0;
                let col = if self.next_f32() > 0.5 {
                    0xFFC266
                } else {
                    0x4CE8FF
                };
                let px = mx + self.rand_signed() * 5.0;
                let py = my + self.rand_signed() * 5.0;
                let lifetime = 0.22 + self.next_f32() * 0.16;
                let size = 1.8 + self.next_f32() * 1.0;
                let p = Particle {
                    x: px,
                    y: py,
                    vx: ang.cos() * spd,
                    vy: ang.sin() * spd,
                    age: 0.0,
                    lifetime,
                    size,
                    color: col,
                    kind: ParticleKind::Spark,
                };
                self.push_particle(p);
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.age += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.kind == ParticleKind::Spark || p.kind == ParticleKind::Dust {
                p.vx *= (1.0 - 4.5 * dt).max(0.0);
                p.vy *= (1.0 - 4.5 * dt).max(0.0);
            } else if p.kind == ParticleKind::Smoke {
                p.size += 3.5 * dt;
            }
        }
        self.particles.retain(|p| p.age < p.lifetime);

        if let Some(mut b) = self.beam {
            b.age += dt;
            if b.age >= b.duration {
                self.beam = None;
            } else {
                self.beam = Some(b);
            }
        }

        let pop_dur = 0.22;
        self.pop_anims.retain(|_, t| {
            *t += dt / pop_dur;
            *t < 1.0
        });

        let pulse_dur = 0.45;
        self.silo_pulses.retain(|_, t| {
            *t += dt / pulse_dur;
            *t < 1.0
        });

        for tag in &mut self.floating_tags {
            tag.age += dt;
            tag.wy -= 18.0 * dt;
        }
        self.floating_tags.retain(|t| t.age < t.duration);
    }

    #[inline]
    pub fn building_scale(&self, cx: i32, cy: i32) -> f32 {
        let Some(&t) = self.pop_anims.get(&(cx, cy)) else {
            return 1.0;
        };
        if t < 0.65 {
            let u = t / 0.65;
            0.72 + (1.09 - 0.72) * (1.0 - (1.0 - u) * (1.0 - u))
        } else {
            let u = (t - 0.65) / 0.35;
            1.09 - 0.09 * u
        }
    }
}
